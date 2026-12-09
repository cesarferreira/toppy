use std::collections::HashSet;
use std::time::{Duration, Instant};

use sysinfo::Signal;

use crate::{
    config::Config,
    metrics::{
        collector::{Collector, CpuSnapshot, MemorySnapshot, MetricsSnapshot},
        io::IoSnapshot,
    },
    process::{
        group::{GroupRow, ProcessGroup, build_groups, flatten_groups},
        model::{ProcessIdentity, ProcessRow, SortColumn, filter_indices, sort_processes},
        tree::ProcessTree,
    },
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewMode {
    Table,
    Tree,
    Grouped,
}

impl ViewMode {
    /// Stable lowercase name used in the config file.
    pub fn config_key(self) -> &'static str {
        match self {
            Self::Table => "table",
            Self::Tree => "tree",
            Self::Grouped => "grouped",
        }
    }

    pub fn from_config_key(key: &str) -> Option<Self> {
        match key {
            "table" => Some(Self::Table),
            "tree" => Some(Self::Tree),
            "grouped" => Some(Self::Grouped),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Overlay {
    Help,
    KillMenu(ProcessIdentity),
    FilterInput,
}

pub struct App {
    pub processes: Vec<ProcessRow>,
    pub filtered_indices: Vec<usize>,
    pub tree: ProcessTree,
    pub tree_expanded: HashSet<u32>,
    pub flat_tree: Vec<(u32, usize, bool)>,
    pub groups: Vec<ProcessGroup>,
    pub group_expanded: HashSet<String>,
    pub group_rows: Vec<GroupRow>,
    pub cpu: CpuSnapshot,
    pub memory: MemorySnapshot,
    pub io: IoSnapshot,
    pub warmed_up: bool,
    pub sort: SortColumn,
    pub sort_desc: bool,
    pub selected: usize,
    pub followed_process: Option<ProcessIdentity>,
    pub scroll_offset: usize,
    pub filter: String,
    pub mode: ViewMode,
    pub overlay: Option<Overlay>,
    pub refresh_ms: u64,
    /// Interval saved to the config; a `--refresh-rate` flag does not overwrite it.
    saved_refresh_ms: u64,
    pub visible_rows: u16,
    pub cpu_cores_expanded: bool,
    pub show_full_command: bool,
    pub show_io: bool,
    pub show_pid: bool,
    status_message: Option<String>,
    status_message_until: Option<Instant>,
    pub should_quit: bool,
    collector: Collector,
}

impl App {
    /// `refresh_override` comes from `--refresh-rate` and wins over the saved interval.
    pub fn new(refresh_override: Option<u64>) -> Self {
        let settings = Config::load();
        let refresh_ms = refresh_override
            .unwrap_or(settings.refresh_ms)
            .clamp(crate::input::MIN_REFRESH_MS, crate::input::MAX_REFRESH_MS);
        let mut collector = Collector::new();
        collector.warmup();
        let snapshot = collector.refresh();

        let mut app = Self {
            processes: snapshot.processes,
            filtered_indices: Vec::new(),
            tree: ProcessTree::build(&[]),
            tree_expanded: HashSet::new(),
            flat_tree: Vec::new(),
            groups: Vec::new(),
            group_expanded: HashSet::new(),
            group_rows: Vec::new(),
            cpu: snapshot.cpu,
            memory: snapshot.memory,
            io: snapshot.io,
            warmed_up: snapshot.warmed_up,
            sort: settings.sort,
            sort_desc: settings.sort_desc,
            selected: 0,
            followed_process: None,
            scroll_offset: 0,
            filter: String::new(),
            mode: settings.view,
            overlay: None,
            refresh_ms,
            saved_refresh_ms: settings.refresh_ms,
            visible_rows: 10,
            cpu_cores_expanded: settings.cpu_cores_expanded,
            show_full_command: settings.show_full_command,
            show_io: settings.show_io,
            show_pid: settings.show_pid,
            status_message: None,
            status_message_until: None,
            should_quit: false,
            collector,
        };
        app.rebuild_view();
        app
    }

    pub fn tick(&mut self) {
        let snapshot = self.collector.refresh();
        self.apply_snapshot(snapshot);
        if self
            .status_message_until
            .is_some_and(|until| Instant::now() >= until)
        {
            self.status_message = None;
            self.status_message_until = None;
        }
    }

    fn set_status_message(&mut self, message: impl Into<String>) {
        self.status_message = Some(message.into());
        self.status_message_until = Some(Instant::now() + Duration::from_secs(3));
    }

    pub fn status_message(&self) -> Option<&str> {
        self.status_message_until
            .filter(|&until| Instant::now() < until)?;
        self.status_message.as_deref()
    }

    pub fn force_refresh(&mut self) {
        self.tick();
        self.set_status_message("refreshed");
    }

    pub fn slower_refresh(&mut self) {
        self.refresh_ms = (self.refresh_ms + 500).min(crate::input::MAX_REFRESH_MS);
        self.saved_refresh_ms = self.refresh_ms;
        self.save_config();
        self.set_status_message(format!("refresh {}ms", self.refresh_ms));
    }

    pub fn faster_refresh(&mut self) {
        self.refresh_ms = self
            .refresh_ms
            .saturating_sub(500)
            .max(crate::input::MIN_REFRESH_MS);
        self.saved_refresh_ms = self.refresh_ms;
        self.save_config();
        self.set_status_message(format!("refresh {}ms", self.refresh_ms));
    }

    fn apply_snapshot(&mut self, snapshot: MetricsSnapshot) {
        // Do not carry expansion state across PID reuse.
        if !self.tree_expanded.is_empty() {
            let expanded_identities: HashSet<_> = self
                .processes
                .iter()
                .filter(|process| self.tree_expanded.contains(&process.pid))
                .map(ProcessRow::identity)
                .collect();
            self.tree_expanded = snapshot
                .processes
                .iter()
                .filter(|process| expanded_identities.contains(&process.identity()))
                .map(|process| process.pid)
                .collect();
        }
        self.cpu = snapshot.cpu;
        self.memory = snapshot.memory;
        self.io = snapshot.io;
        self.warmed_up = snapshot.warmed_up;
        self.processes = snapshot.processes;
        self.rebuild_view();
    }

    pub fn rebuild_view(&mut self) {
        sort_processes(
            &mut self.processes,
            self.sort,
            self.sort_desc,
            self.show_full_command,
        );
        self.filtered_indices = filter_indices(&self.processes, &self.filter);
        if self.mode == ViewMode::Tree {
            self.tree = ProcessTree::build(&self.processes);
            self.rebuild_flat_tree();
        } else {
            self.flat_tree.clear();
        }
        if self.mode == ViewMode::Grouped {
            self.rebuild_groups();
        } else {
            self.groups.clear();
            self.group_rows.clear();
        }
        if let Some(identity) = self.followed_process {
            let position = match self.mode {
                ViewMode::Tree => self.flat_tree.iter().position(|(pid, _, _)| {
                    self.tree
                        .by_pid
                        .get(pid)
                        .is_some_and(|node| self.processes[node.index].identity() == identity)
                }),
                ViewMode::Grouped => (0..self.group_rows.len()).position(|row| {
                    self.process_at_group_row(row)
                        .is_some_and(|p| p.identity() == identity)
                }),
                ViewMode::Table => self
                    .filtered_indices
                    .iter()
                    .position(|&i| self.processes[i].identity() == identity),
            };
            if let Some(position) = position {
                self.selected = position;
            } else {
                self.followed_process = None;
                self.set_status_message(format!(
                    "stopped following PID {} (no longer visible)",
                    identity.pid
                ));
            }
        }
        self.clamp_selection();
        self.ensure_visible();
    }

    fn rebuild_flat_tree(&mut self) {
        if !self.filter.is_empty() {
            let mut visible = HashSet::new();
            for &index in &self.filtered_indices {
                let mut current = Some(self.processes[index].pid);
                while let Some(pid) = current {
                    if !visible.insert(pid) {
                        break;
                    }
                    current = self
                        .tree
                        .by_pid
                        .get(&pid)
                        .and_then(|node| self.processes[node.index].parent_pid);
                }
            }
            self.flat_tree = self.tree.flatten_visible(&visible);
            self.flat_tree.retain(|(pid, _, _)| visible.contains(pid));
            return;
        }
        self.flat_tree = self.tree.flatten_visible(&self.tree_expanded);
    }

    fn rebuild_groups(&mut self) {
        self.groups = build_groups(
            &self.processes,
            &self.filtered_indices,
            self.sort,
            self.sort_desc,
        );
        self.group_rows = flatten_groups(&self.groups, &self.group_expanded);
    }

    /// The single process a grouped-view row stands for: a member row, or a
    /// group that holds only one process. Multi-process group rows have none.
    fn process_at_group_row(&self, row: usize) -> Option<&ProcessRow> {
        match *self.group_rows.get(row)? {
            GroupRow::Member(i) => Some(&self.processes[i]),
            GroupRow::Group(gi) => match self.groups[gi].members.as_slice() {
                &[i] => Some(&self.processes[i]),
                _ => None,
            },
        }
    }

    pub fn selected_process(&self) -> Option<&ProcessRow> {
        match self.mode {
            ViewMode::Tree => {
                let (pid, _, _) = self.flat_tree.get(self.selected)?;
                let node = self.tree.by_pid.get(pid)?;
                Some(&self.processes[node.index])
            }
            ViewMode::Grouped => self.process_at_group_row(self.selected),
            ViewMode::Table => self
                .filtered_indices
                .get(self.selected)
                .map(|&i| &self.processes[i]),
        }
    }

    pub fn list_len(&self) -> usize {
        match self.mode {
            ViewMode::Tree => self.flat_tree.len(),
            ViewMode::Grouped => self.group_rows.len(),
            ViewMode::Table => self.filtered_indices.len(),
        }
    }

    pub fn move_selection(&mut self, delta: i32) {
        self.stop_following();
        let len = self.list_len();
        if len == 0 {
            self.selected = 0;
            self.scroll_offset = 0;
            return;
        }

        let new = (self.selected as i32 + delta).clamp(0, len as i32 - 1) as usize;
        self.selected = new;
        self.ensure_visible();
    }

    pub fn move_page(&mut self, page_size: u16, up: bool) {
        let delta = if up {
            -(page_size as i32)
        } else {
            page_size as i32
        };
        self.move_selection(delta);
    }

    pub fn move_home(&mut self) {
        self.stop_following();
        self.selected = 0;
        self.scroll_offset = 0;
    }

    pub fn move_end(&mut self) {
        self.stop_following();
        let len = self.list_len();
        if len == 0 {
            return;
        }
        self.selected = len - 1;
        self.ensure_visible();
    }

    fn ensure_visible(&mut self) {
        let visible = self.visible_rows.max(1) as usize;
        if self.selected < self.scroll_offset {
            self.scroll_offset = self.selected;
        } else if self.selected >= self.scroll_offset + visible {
            self.scroll_offset = self.selected + 1 - visible;
        }
    }

    fn clamp_selection(&mut self) {
        let len = self.list_len();
        if len == 0 {
            self.selected = 0;
            self.scroll_offset = 0;
            return;
        }
        if self.selected >= len {
            self.selected = len - 1;
        }
        if self.scroll_offset > self.selected {
            self.scroll_offset = self.selected;
        }
    }

    pub fn set_sort(&mut self, column: SortColumn) {
        if self.sort == column {
            self.sort_desc = !self.sort_desc;
        } else {
            self.sort = column;
            self.sort_desc = column != SortColumn::Pid;
        }
        self.save_config();
        self.rebuild_view();
    }

    pub fn enter_filter(&mut self) {
        self.overlay = Some(Overlay::FilterInput);
    }

    pub fn push_filter_char(&mut self, ch: char) {
        self.filter.push(ch);
        self.rebuild_view();
        self.move_home();
    }

    pub fn pop_filter_char(&mut self) {
        self.filter.pop();
        self.rebuild_view();
        self.move_home();
    }

    pub fn clear_filter(&mut self) {
        self.filter.clear();
        self.rebuild_view();
        self.move_home();
    }

    pub fn exit_overlay(&mut self) {
        self.overlay = None;
    }

    pub fn toggle_help(&mut self) {
        self.overlay = if self.overlay == Some(Overlay::Help) {
            None
        } else {
            Some(Overlay::Help)
        };
    }

    pub fn toggle_tree(&mut self) {
        self.switch_mode(ViewMode::Tree);
    }

    pub fn toggle_grouped(&mut self) {
        self.switch_mode(ViewMode::Grouped);
    }

    /// Enter `mode`, or return to the table if it is already active.
    fn switch_mode(&mut self, mode: ViewMode) {
        self.stop_following();
        self.mode = if self.mode == mode {
            ViewMode::Table
        } else {
            mode
        };
        self.selected = 0;
        self.scroll_offset = 0;
        self.save_config();
        self.rebuild_view();
    }

    pub fn toggle_cpu_cores(&mut self) {
        self.cpu_cores_expanded = !self.cpu_cores_expanded;
        self.save_config();
        self.set_status_message(if self.cpu_cores_expanded {
            "CPU per-core view"
        } else {
            "CPU average view"
        });
    }

    pub fn toggle_io(&mut self) {
        self.show_io = !self.show_io;
        self.save_config();
        self.set_status_message(if self.show_io {
            "showing disk and network IO"
        } else {
            "hiding disk and network IO"
        });
    }

    pub fn toggle_pid(&mut self) {
        self.show_pid = !self.show_pid;
        self.save_config();
        self.set_status_message(if self.show_pid {
            "showing PID"
        } else {
            "hiding PID"
        });
    }

    pub fn toggle_full_command(&mut self) {
        self.show_full_command = !self.show_full_command;
        self.save_config();
        self.rebuild_view();
        self.set_status_message(if self.show_full_command {
            "showing full command"
        } else {
            "showing program name"
        });
    }

    fn save_config(&self) {
        let _ = Config {
            cpu_cores_expanded: self.cpu_cores_expanded,
            show_full_command: self.show_full_command,
            show_io: self.show_io,
            show_pid: self.show_pid,
            sort: self.sort,
            sort_desc: self.sort_desc,
            view: self.mode,
            refresh_ms: self.saved_refresh_ms,
        }
        .save();
    }

    pub fn open_kill_menu(&mut self) {
        if let Some(process) = self.selected_process() {
            self.overlay = Some(Overlay::KillMenu(process.identity()));
        }
    }

    pub fn toggle_follow(&mut self) {
        if self.followed_process.is_some() {
            self.stop_following();
        } else if let Some(process) = self.selected_process() {
            self.followed_process = Some(process.identity());
        }
    }

    fn stop_following(&mut self) {
        if self.followed_process.take().is_some() {
            self.set_status_message("follow off");
        }
    }

    pub fn kill_selected(&mut self, signal: Signal) {
        let Some(Overlay::KillMenu(target)) = self.overlay else {
            return;
        };
        let pid = target.pid;

        match crate::process::actions::kill_process(target, signal) {
            Ok(()) => {
                self.set_status_message(format!(
                    "sent {} to pid {pid}",
                    crate::process::actions::signal_label(signal)
                ));
            }
            Err(err) => {
                self.set_status_message(format!("kill failed: {err:#}"));
            }
        }
        self.exit_overlay();
    }

    pub fn toggle_selected_node(&mut self) {
        match self.mode {
            ViewMode::Tree => self.toggle_tree_node(),
            ViewMode::Grouped => self.toggle_group_node(),
            ViewMode::Table => {}
        }
    }

    pub fn collapse_selected_node(&mut self) {
        match self.mode {
            ViewMode::Tree => self.collapse_selected_tree_node(),
            ViewMode::Grouped => self.collapse_selected_group(),
            ViewMode::Table => {}
        }
    }

    fn selected_group(&self) -> Option<usize> {
        match *self.group_rows.get(self.selected)? {
            GroupRow::Group(gi) => Some(gi),
            GroupRow::Member(i) => self.groups.iter().position(|g| g.members.contains(&i)),
        }
    }

    fn toggle_group_node(&mut self) {
        let Some(gi) = self.selected_group() else {
            return;
        };
        let group = &self.groups[gi];
        if group.members.len() < 2 {
            return;
        }
        if !self.group_expanded.remove(&group.name) {
            self.group_expanded.insert(group.name.clone());
        }
        self.reflatten_groups_keeping(gi);
    }

    fn collapse_selected_group(&mut self) {
        let Some(gi) = self.selected_group() else {
            return;
        };
        if self.group_expanded.remove(&self.groups[gi].name) {
            self.reflatten_groups_keeping(gi);
        }
    }

    /// Re-flatten after expanding or collapsing, keeping the cursor on group `gi`.
    fn reflatten_groups_keeping(&mut self, gi: usize) {
        self.group_rows = flatten_groups(&self.groups, &self.group_expanded);
        if let Some(row) = self
            .group_rows
            .iter()
            .position(|&r| r == GroupRow::Group(gi))
        {
            self.selected = row;
        }
        self.clamp_selection();
        self.ensure_visible();
    }

    pub fn toggle_tree_node(&mut self) {
        if self.mode != ViewMode::Tree {
            return;
        }
        let Some(&(pid, _, has_children)) = self.flat_tree.get(self.selected) else {
            return;
        };
        if !has_children {
            return;
        }
        if !self.tree_expanded.remove(&pid) {
            self.tree_expanded.insert(pid);
        }
        self.rebuild_flat_tree();
    }

    pub fn collapse_selected_tree_node(&mut self) {
        if self.mode != ViewMode::Tree {
            return;
        }
        let Some(&(pid, _, _)) = self.flat_tree.get(self.selected) else {
            return;
        };
        if self.tree_expanded.remove(&pid) {
            self.rebuild_flat_tree();
        }
    }
}

#[cfg(test)]
pub(crate) mod tests;
