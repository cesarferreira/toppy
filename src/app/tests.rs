use super::*;

pub(crate) fn row(pid: u32, cpu: f32, parent_pid: Option<u32>) -> ProcessRow {
    ProcessRow {
        pid,
        start_time: u64::from(pid),
        cpu,
        parent_pid,
        mem_bytes: 4096,
        cmd: format!("worker-{pid} --jobs"),
        cmd_lower: format!("worker-{pid} --jobs"),
        name: format!("worker-{pid}"),
        name_lower: format!("worker-{pid}"),
    }
}

pub(crate) fn fixture() -> App {
    let mut app = App {
        processes: vec![
            row(10, 10.0, None),
            row(20, 90.0, Some(10)),
            row(30, 50.0, None),
        ],
        filtered_indices: Vec::new(),
        tree: ProcessTree::build(&[]),
        tree_expanded: HashSet::new(),
        flat_tree: Vec::new(),
        groups: Vec::new(),
        group_expanded: HashSet::new(),
        group_rows: Vec::new(),
        cpu: CpuSnapshot {
            per_core: vec![25.0],
            global: 25.0,
        },
        memory: MemorySnapshot {
            total: 8192,
            used: 4096,
            available: 4096,
            swap_total: 0,
            swap_used: 0,
        },
        io: IoSnapshot::default(),
        warmed_up: true,
        sort: SortColumn::Cpu,
        sort_desc: true,
        selected: 0,
        followed_process: None,
        scroll_offset: 0,
        filter: String::new(),
        mode: ViewMode::Table,
        overlay: None,
        refresh_ms: 1500,
        saved_refresh_ms: 1500,
        visible_rows: 10,
        cpu_cores_expanded: false,
        show_full_command: true,
        show_io: false,
        show_pid: true,
        status_message: None,
        status_message_until: None,
        should_quit: false,
        collector: Collector::new(),
    };
    app.rebuild_view();
    app
}

#[test]
fn follow_sort_keeps_selected_process() {
    let mut app = fixture();
    press_follow(&mut app);
    assert_eq!(app.selected_process().unwrap().pid, 20);
    app.set_sort(SortColumn::Pid);
    assert_eq!(app.selected_process().unwrap().pid, 20);
}

#[test]
fn follow_refresh_keeps_selected_process_after_cpu_reordering() {
    let mut app = fixture();
    press_follow(&mut app);
    app.apply_snapshot(MetricsSnapshot {
        cpu: app.cpu.clone(),
        memory: app.memory.clone(),
        io: app.io,
        warmed_up: true,
        processes: vec![
            row(10, 99.0, None),
            row(20, 1.0, Some(10)),
            row(30, 50.0, None),
        ],
    });
    assert_eq!(app.selected_process().unwrap().pid, 20);
}

fn press_follow(app: &mut App) {
    use crossterm::event::{Event, KeyCode, KeyEvent, KeyModifiers};
    crate::input::handle_event(
        app,
        Event::Key(KeyEvent::new(KeyCode::Char('f'), KeyModifiers::NONE)),
    );
}

fn reorder_snapshot(app: &App) -> MetricsSnapshot {
    MetricsSnapshot {
        cpu: app.cpu.clone(),
        memory: app.memory.clone(),
        io: app.io,
        warmed_up: true,
        processes: vec![
            row(10, 99.0, None),
            row(20, 1.0, Some(10)),
            row(30, 50.0, None),
        ],
    }
}

#[test]
fn default_refresh_keeps_top_row_and_viewport_stationary() {
    let mut app = fixture();
    app.visible_rows = 1;
    app.apply_snapshot(reorder_snapshot(&app));
    assert_eq!(app.selected, 0);
    assert_eq!(app.scroll_offset, 0);
    assert_eq!(app.selected_process().unwrap().pid, 10);
}

#[test]
fn default_sort_keeps_selected_row_instead_of_chasing_process() {
    let mut app = fixture();
    app.set_sort(SortColumn::Pid);
    assert_eq!(app.selected, 0);
    assert_eq!(app.scroll_offset, 0);
    assert_eq!(app.selected_process().unwrap().pid, 10);
}

#[test]
fn default_refresh_preserves_a_scrolled_viewport() {
    let mut app = fixture();
    app.visible_rows = 1;
    app.move_selection(1);
    assert_eq!(app.selected_process().unwrap().pid, 30);
    let mut snapshot = reorder_snapshot(&app);
    snapshot.processes[2].cpu = 100.0;
    app.apply_snapshot(snapshot);
    assert_eq!(app.selected, 1);
    assert_eq!(app.scroll_offset, 1);
    assert_eq!(app.selected_process().unwrap().pid, 10);
}

#[test]
fn follow_toggle_tracks_then_releases_selected_process() {
    let mut app = fixture();
    app.visible_rows = 1;
    press_follow(&mut app);
    app.apply_snapshot(reorder_snapshot(&app));
    assert_eq!(app.selected_process().unwrap().pid, 20);
    assert_eq!(app.selected, 2);
    assert_eq!(app.scroll_offset, 2);
    press_follow(&mut app);
    let mut snapshot = reorder_snapshot(&app);
    snapshot.processes[1].cpu = 100.0;
    app.apply_snapshot(snapshot);
    assert_eq!(app.selected, 2);
    assert_eq!(app.scroll_offset, 2);
    assert_eq!(app.selected_process().unwrap().pid, 30);
}

#[test]
fn follow_stops_when_pid_is_reused_and_does_not_reattach() {
    let mut app = fixture();
    press_follow(&mut app);
    let mut snapshot = reorder_snapshot(&app);
    snapshot.processes[1].start_time = 200;
    app.apply_snapshot(snapshot);
    assert_eq!(app.followed_process, None);
    assert_eq!(app.selected, 0);
    assert!(
        app.status_message()
            .unwrap()
            .contains("stopped following PID 20")
    );
    let mut snapshot = reorder_snapshot(&app);
    snapshot.processes[1].cpu = 100.0;
    snapshot.processes[1].start_time = 200;
    app.apply_snapshot(snapshot);
    assert_eq!(app.selected, 0);
    assert_eq!(app.followed_process, None);
}

#[test]
fn follow_stops_when_target_exits() {
    let mut app = fixture();
    press_follow(&mut app);
    let mut snapshot = reorder_snapshot(&app);
    snapshot.processes.retain(|process| process.pid != 20);
    app.apply_snapshot(snapshot);
    assert_eq!(app.followed_process, None);
    assert_eq!(app.selected_process().unwrap().pid, 10);
}

#[test]
fn empty_list_cannot_enable_follow() {
    let mut app = fixture();
    app.filter = "no-such-process".into();
    app.rebuild_view();
    press_follow(&mut app);
    assert_eq!(app.followed_process, None);
}

#[test]
fn navigation_stops_following_without_snapback_on_refresh() {
    for navigate in [App::move_home, App::move_end] {
        let mut app = fixture();
        press_follow(&mut app);
        navigate(&mut app);
        let selected = app.selected;
        app.apply_snapshot(reorder_snapshot(&app));
        assert_eq!(app.followed_process, None);
        assert_eq!(app.selected, selected);
    }
    let mut app = fixture();
    press_follow(&mut app);
    app.move_selection(1);
    app.apply_snapshot(reorder_snapshot(&app));
    assert_eq!(app.followed_process, None);
    assert_eq!(app.selected, 1);
    assert_eq!(app.selected_process().unwrap().pid, 30);
}

#[test]
fn follow_survives_help_and_kill_menu_refreshes() {
    let mut app = fixture();
    press_follow(&mut app);
    app.toggle_help();
    app.apply_snapshot(reorder_snapshot(&app));
    assert_eq!(app.selected_process().unwrap().pid, 20);
    assert_eq!(app.overlay, Some(Overlay::Help));
    app.exit_overlay();
    app.open_kill_menu();
    app.apply_snapshot(reorder_snapshot(&app));
    assert_eq!(app.selected_process().unwrap().pid, 20);
    assert_eq!(
        app.overlay,
        Some(Overlay::KillMenu(ProcessIdentity {
            pid: 20,
            start_time: 20
        }))
    );
}

#[test]
fn kill_target_is_pinned_even_when_normal_mode_selection_changes() {
    let mut app = fixture();
    app.open_kill_menu();
    app.apply_snapshot(reorder_snapshot(&app));
    assert_eq!(app.selected_process().unwrap().pid, 10);
    assert_eq!(
        app.overlay,
        Some(Overlay::KillMenu(ProcessIdentity {
            pid: 20,
            start_time: 20
        }))
    );
}

#[test]
fn switching_view_or_editing_filter_stops_follow() {
    let mut app = fixture();
    press_follow(&mut app);
    app.toggle_tree();
    assert_eq!(app.followed_process, None);
    press_follow(&mut app);
    app.enter_filter();
    app.push_filter_char('x');
    assert_eq!(app.followed_process, None);
}

#[test]
fn follow_in_expanded_tree_tracks_identity_when_siblings_are_inserted() {
    let mut app = fixture();
    app.toggle_tree();
    app.toggle_tree_node();
    app.move_selection(1);
    press_follow(&mut app);
    let mut snapshot = reorder_snapshot(&app);
    snapshot.processes.push(row(15, 80.0, Some(10)));
    app.apply_snapshot(snapshot);
    assert_eq!(app.selected, 2);
    assert_eq!(app.selected_process().unwrap().pid, 20);
    assert_eq!(
        app.followed_process,
        Some(ProcessIdentity {
            pid: 20,
            start_time: 20
        })
    );
}

#[test]
fn tree_kill_menu_keeps_selected_process() {
    let mut app = fixture();
    app.toggle_tree();
    assert_eq!(app.selected_process().unwrap().pid, 10);
    app.open_kill_menu();
    assert_eq!(app.selected_process().unwrap().pid, 10);
    assert_eq!(
        app.overlay,
        Some(Overlay::KillMenu(ProcessIdentity {
            pid: 10,
            start_time: 10
        }))
    );
}

#[test]
fn help_returns_to_expanded_tree() {
    let mut app = fixture();
    app.toggle_tree();
    app.toggle_tree_node();
    app.move_selection(1);
    app.toggle_help();
    app.rebuild_view();
    app.exit_overlay();
    assert_eq!(app.mode, ViewMode::Tree);
    assert_eq!(app.selected_process().unwrap().pid, 20);
    assert!(app.tree_expanded.contains(&10));
}

#[test]
fn filter_returns_to_tree() {
    let mut app = fixture();
    app.toggle_tree();
    app.enter_filter();
    app.push_filter_char('3');
    app.exit_overlay();
    assert_eq!(app.mode, ViewMode::Tree);
}

#[test]
fn filter_in_tree_keeps_matching_child_and_its_ancestors() {
    let mut app = fixture();
    app.toggle_tree();
    app.enter_filter();
    for ch in "worker-20".chars() {
        app.push_filter_char(ch);
    }
    app.exit_overlay();
    assert_eq!(
        app.flat_tree.iter().map(|row| row.0).collect::<Vec<_>>(),
        vec![10, 20]
    );
    app.clear_filter();
    assert_eq!(
        app.flat_tree.iter().map(|row| row.0).collect::<Vec<_>>(),
        vec![10, 30]
    );
}

#[test]
fn kill_target_stays_pinned_when_list_changes() {
    let mut app = fixture();
    app.open_kill_menu();
    app.apply_snapshot(MetricsSnapshot {
        cpu: app.cpu.clone(),
        memory: app.memory.clone(),
        io: app.io,
        warmed_up: true,
        processes: vec![row(10, 99.0, None)],
    });
    assert_eq!(
        app.overlay,
        Some(Overlay::KillMenu(ProcessIdentity {
            pid: 20,
            start_time: 20
        }))
    );
}

#[test]
fn empty_snapshot_resets_selection_without_losing_kill_target() {
    let mut app = fixture();
    app.move_end();
    app.open_kill_menu();
    app.apply_snapshot(MetricsSnapshot {
        cpu: app.cpu.clone(),
        memory: app.memory.clone(),
        io: app.io,
        warmed_up: true,
        processes: vec![],
    });
    assert!(app.selected_process().is_none());
    assert_eq!(app.selected, 0);
    assert_eq!(app.scroll_offset, 0);
    assert!(matches!(app.overlay, Some(Overlay::KillMenu(_))));
}

#[test]
fn action_feedback_survives_an_immediate_scheduled_tick() {
    let mut app = fixture();
    app.slower_refresh();
    app.tick();
    assert_eq!(app.status_message.as_deref(), Some("refresh 2000ms"));
}

#[test]
fn feedback_expires_without_waiting_for_another_tick() {
    let mut app = fixture();
    app.slower_refresh();
    assert_eq!(app.status_message(), Some("refresh 2000ms"));
    app.status_message_until = Some(Instant::now() - Duration::from_millis(1));
    assert_eq!(app.status_message(), None);
}

#[test]
fn refresh_preserves_expansion_only_for_same_live_identities() {
    let mut app = fixture();
    app.tree_expanded = [10, 20, 30].into_iter().collect();
    let mut reused = row(10, 10.0, None);
    reused.start_time = 11;
    app.apply_snapshot(MetricsSnapshot {
        cpu: app.cpu.clone(),
        memory: app.memory.clone(),
        io: app.io,
        warmed_up: true,
        processes: vec![reused, row(20, 90.0, Some(10))],
    });
    assert_eq!(app.tree_expanded, [20].into_iter().collect());
}

#[test]
#[ignore = "manual performance measurement; run in release mode with --nocapture"]
fn measure_expanded_snapshot_refresh() {
    use std::time::Instant;
    let mut app = fixture();
    let processes: Vec<_> = (1..=10_000)
        .map(|pid| row(pid, (pid % 97) as f32, (pid > 1).then_some(pid / 2)))
        .collect();
    app.apply_snapshot(MetricsSnapshot {
        cpu: app.cpu.clone(),
        memory: app.memory.clone(),
        io: app.io,
        warmed_up: true,
        processes: processes.clone(),
    });
    app.toggle_tree();
    app.tree_expanded = (1..=10_000).collect();
    app.rebuild_view();
    let mut times = Vec::new();
    for _ in 0..20 {
        let snapshot = MetricsSnapshot {
            cpu: app.cpu.clone(),
            memory: app.memory.clone(),
            io: app.io,
            warmed_up: true,
            processes: processes.clone(),
        };
        let start = Instant::now();
        app.apply_snapshot(snapshot);
        times.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    times.sort_by(f64::total_cmp);
    println!(
        "full app refresh (10k processes, all expanded): p50={:.3}ms p95={:.3}ms samples=20",
        times[10], times[19]
    );
    assert_eq!(app.flat_tree.len(), 10_000);
}

fn grouped_fixture() -> App {
    let mut app = fixture();
    // Two "chrome" processes (60% CPU total) and one "slack".
    for process in &mut app.processes {
        let name = if process.pid == 30 { "slack" } else { "chrome" };
        process.name = name.into();
        process.name_lower = name.into();
    }
    app.toggle_grouped();
    app
}

#[test]
fn grouped_view_sums_processes_sharing_a_name() {
    let app = grouped_fixture();
    assert_eq!(app.mode, ViewMode::Grouped);
    assert_eq!(app.list_len(), 2);
    let chrome = &app.groups[0];
    assert_eq!(chrome.name, "chrome");
    assert_eq!(chrome.members.len(), 2);
    assert!((chrome.cpu - 100.0).abs() < f32::EPSILON);
    assert_eq!(chrome.mem_bytes, 8192);
    // A multi-process group is not a single kill/follow target.
    assert!(app.selected_process().is_none());
}

#[test]
fn grouped_view_expands_and_collapses_from_member_rows() {
    let mut app = grouped_fixture();
    app.toggle_selected_node();
    assert_eq!(app.list_len(), 4);
    app.move_selection(1);
    let member = app.selected_process().unwrap().pid;
    assert!(member == 10 || member == 20);

    app.collapse_selected_node();
    assert_eq!(app.list_len(), 2);
    assert_eq!(app.selected, 0, "cursor returns to the collapsed group");
}

#[test]
fn grouped_single_process_group_is_a_kill_and_follow_target() {
    let mut app = grouped_fixture();
    app.move_selection(1);
    assert_eq!(app.selected_process().unwrap().pid, 30);
    app.open_kill_menu();
    assert!(matches!(app.overlay, Some(Overlay::KillMenu(id)) if id.pid == 30));
}

#[test]
fn grouped_follow_tracks_member_across_refresh() {
    let mut app = grouped_fixture();
    app.toggle_selected_node();
    app.move_selection(2);
    let pid = app.selected_process().unwrap().pid;
    app.toggle_follow();
    app.set_sort(SortColumn::Pid);
    assert_eq!(app.selected_process().unwrap().pid, pid);
}

#[test]
fn grouped_filter_only_counts_matching_processes() {
    let mut app = grouped_fixture();
    app.filter = "worker-20".into();
    app.rebuild_view();
    assert_eq!(app.groups.len(), 1);
    assert_eq!(app.groups[0].members.len(), 1);
    assert_eq!(app.selected_process().unwrap().pid, 20);
}

#[test]
fn group_and_tree_keys_switch_between_views() {
    let mut app = grouped_fixture();
    app.toggle_tree();
    assert_eq!(app.mode, ViewMode::Tree);
    app.toggle_grouped();
    assert_eq!(app.mode, ViewMode::Grouped);
    app.toggle_grouped();
    assert_eq!(app.mode, ViewMode::Table);
}
