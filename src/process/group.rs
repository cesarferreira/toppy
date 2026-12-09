use std::collections::{HashMap, HashSet};

use crate::process::model::{ProcessRow, SortColumn};

/// Processes that share a program name, with summed CPU and memory.
#[derive(Debug, Clone)]
pub struct ProcessGroup {
    pub name: String,
    pub name_lower: String,
    /// Indices into the process list, in the list's (already sorted) order.
    pub members: Vec<usize>,
    pub cpu: f32,
    pub mem_bytes: u64,
    pub min_pid: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroupRow {
    /// Index into the group list.
    Group(usize),
    /// Index into the process list.
    Member(usize),
}

/// Group the given processes by program name and sort the groups by their totals.
pub fn build_groups(
    processes: &[ProcessRow],
    indices: &[usize],
    column: SortColumn,
    desc: bool,
) -> Vec<ProcessGroup> {
    let mut groups: Vec<ProcessGroup> = Vec::new();
    let mut by_name: HashMap<&str, usize> = HashMap::new();
    for &i in indices {
        let p = &processes[i];
        let gi = *by_name.entry(p.name.as_str()).or_insert_with(|| {
            groups.push(ProcessGroup {
                name: p.name.clone(),
                name_lower: p.name_lower.clone(),
                members: Vec::new(),
                cpu: 0.0,
                mem_bytes: 0,
                min_pid: u32::MAX,
            });
            groups.len() - 1
        });
        let group = &mut groups[gi];
        group.members.push(i);
        group.cpu += p.cpu;
        group.mem_bytes += p.mem_bytes;
        group.min_pid = group.min_pid.min(p.pid);
    }

    groups.sort_by(|a, b| {
        let ord = match column {
            SortColumn::Pid => a.min_pid.cmp(&b.min_pid),
            SortColumn::Cpu => a
                .cpu
                .partial_cmp(&b.cpu)
                .unwrap_or(std::cmp::Ordering::Equal),
            SortColumn::Mem => a.mem_bytes.cmp(&b.mem_bytes),
            SortColumn::Command => a.name_lower.cmp(&b.name_lower),
        };
        // Equal totals fall back to name so rows do not shuffle between refreshes.
        let ord = if desc { ord.reverse() } else { ord };
        ord.then_with(|| a.name.cmp(&b.name))
    });
    groups
}

/// Visible rows: every group, plus members of expanded multi-process groups.
pub fn flatten_groups(groups: &[ProcessGroup], expanded: &HashSet<String>) -> Vec<GroupRow> {
    let mut rows = Vec::with_capacity(groups.len());
    for (gi, group) in groups.iter().enumerate() {
        rows.push(GroupRow::Group(gi));
        if group.members.len() > 1 && expanded.contains(&group.name) {
            rows.extend(group.members.iter().map(|&i| GroupRow::Member(i)));
        }
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    fn proc(pid: u32, name: &str, cpu: f32, mem_bytes: u64) -> ProcessRow {
        ProcessRow {
            pid,
            start_time: 0,
            cpu,
            mem_bytes,
            cmd: name.into(),
            cmd_lower: name.to_lowercase(),
            name: name.into(),
            name_lower: name.to_lowercase(),
            parent_pid: None,
        }
    }

    #[test]
    fn groups_sum_cpu_and_memory_by_name() {
        let processes = vec![
            proc(1, "chrome", 1.0, 100),
            proc(2, "slack", 5.0, 300),
            proc(3, "chrome", 2.0, 400),
        ];
        let groups = build_groups(&processes, &[0, 1, 2], SortColumn::Mem, true);
        assert_eq!(groups.len(), 2);
        assert_eq!(groups[0].name, "chrome");
        assert_eq!(groups[0].members, vec![0, 2]);
        assert_eq!(groups[0].mem_bytes, 500);
        assert!((groups[0].cpu - 3.0).abs() < f32::EPSILON);
        assert_eq!(groups[0].min_pid, 1);

        let by_cpu = build_groups(&processes, &[0, 1, 2], SortColumn::Cpu, true);
        assert_eq!(by_cpu[0].name, "slack");
    }

    #[test]
    fn only_given_indices_are_grouped() {
        let processes = vec![proc(1, "chrome", 1.0, 100), proc(2, "chrome", 2.0, 400)];
        let groups = build_groups(&processes, &[1], SortColumn::Mem, true);
        assert_eq!(groups[0].members, vec![1]);
        assert_eq!(groups[0].mem_bytes, 400);
    }

    #[test]
    fn flatten_expands_only_multi_process_groups() {
        let processes = vec![
            proc(1, "chrome", 1.0, 100),
            proc(2, "chrome", 2.0, 400),
            proc(3, "slack", 5.0, 300),
        ];
        let groups = build_groups(&processes, &[0, 1, 2], SortColumn::Mem, true);
        let collapsed = flatten_groups(&groups, &HashSet::new());
        assert_eq!(collapsed, vec![GroupRow::Group(0), GroupRow::Group(1)]);

        let expanded: HashSet<String> = ["chrome".to_string(), "slack".to_string()].into();
        assert_eq!(
            flatten_groups(&groups, &expanded),
            vec![
                GroupRow::Group(0),
                GroupRow::Member(0),
                GroupRow::Member(1),
                GroupRow::Group(1),
            ]
        );
    }
}
