use ratatui::{
    Frame,
    layout::Rect,
    style::{Color, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph},
};

use crate::{
    app::App,
    metrics::format,
    process::group::GroupRow,
    theme::{self, GROUP_BORDER},
    ui::{
        row::{command_spans, mem_pct, process_line},
        text::truncate_to_width,
    },
};

pub fn render_groups(frame: &mut Frame, area: Rect, app: &App) {
    let dir = if app.sort_desc { "desc" } else { "asc" };
    let filter = if app.filter.is_empty() {
        String::new()
    } else {
        format!("  filter: {}", app.filter)
    };
    let title = format!(" Process Groups  sort: {} {dir}{filter} ", app.sort.label());
    let block = Block::default()
        .title(title)
        .borders(Borders::ALL)
        .border_style(Style::default().fg(GROUP_BORDER));

    let inner = block.inner(area);
    frame.render_widget(block, area);

    if inner.height < 2 {
        return;
    }

    let mut header_spans = Vec::new();
    if app.show_pid {
        header_spans.push(Span::styled("    PID", theme::header_style()));
    } else {
        header_spans.push(Span::styled("  ", theme::header_style()));
    }
    header_spans.extend([
        Span::styled("    CPU%", theme::header_style()),
        Span::styled("      MEM", theme::header_style()),
        Span::styled("  COMMAND", theme::header_style()),
    ]);
    frame.render_widget(
        Paragraph::new(Line::from(header_spans)),
        Rect { height: 1, ..inner },
    );

    let list_area = Rect {
        y: inner.y + 1,
        height: inner.height.saturating_sub(1),
        ..inner
    };

    let mut lines = Vec::new();
    for (row_idx, &row) in app
        .group_rows
        .iter()
        .skip(app.scroll_offset)
        .take(list_area.height as usize)
        .enumerate()
    {
        let selected = row_idx + app.scroll_offset == app.selected;
        lines.push(match row {
            GroupRow::Group(gi) => group_line(app, gi, selected, list_area.width),
            GroupRow::Member(i) => member_line(app, i, selected, list_area.width),
        });
    }

    if lines.is_empty() {
        lines.push(Line::from(Span::styled(
            "  no matching processes",
            theme::dim_style(),
        )));
    }

    for (line, area) in lines.into_iter().zip(list_area.rows()) {
        frame.render_widget(line, area);
    }
}

fn group_line(app: &App, gi: usize, selected: bool, width: u16) -> Line<'static> {
    let group = &app.groups[gi];
    let count = group.members.len();
    let (branch, pid) = match group.members.as_slice() {
        &[i] => ("  ", app.processes[i].pid.to_string()),
        _ if app.group_expanded.contains(&group.name) => ("▼ ", String::new()),
        _ => ("▶ ", String::new()),
    };
    let head = if app.show_pid {
        format!("{branch}{pid:>7} ")
    } else {
        branch.to_string()
    };
    let mem_pct = if app.memory.total == 0 {
        0.0
    } else {
        (group.mem_bytes as f64 * 100.0 / app.memory.total as f64) as f32
    };
    let colors = theme::row_colors(group.cpu, mem_pct);
    let cpu = format!("{:>6.1}% ", group.cpu);
    let mem = format!("{:>8} ", format::format_bytes(group.mem_bytes));
    let prefix_len = head.chars().count() + cpu.len() + mem.len();
    let cmd_width = (width as usize).saturating_sub(prefix_len).max(1);

    let mut spans = vec![
        Span::styled(head, Style::default().fg(colors.base)),
        Span::styled(cpu, Style::default().fg(colors.cpu)),
        Span::styled(mem, Style::default().fg(colors.mem)),
    ];
    if count > 1 {
        let suffix = format!(" ×{count}");
        let name_width = cmd_width.saturating_sub(suffix.chars().count()).max(1);
        spans.push(Span::styled(
            truncate_to_width(&group.name, name_width),
            Style::default().fg(Color::White),
        ));
        spans.push(Span::styled(suffix, theme::dim_style()));
    } else {
        spans.push(Span::styled(
            truncate_to_width(&group.name, cmd_width),
            Style::default().fg(Color::White),
        ));
    }
    process_line(spans, selected)
}

fn member_line(app: &App, i: usize, selected: bool, width: u16) -> Line<'static> {
    let proc = &app.processes[i];
    let head = if app.show_pid {
        format!("  {:>7} ", proc.pid)
    } else {
        "  ".to_string()
    };
    let colors = theme::row_colors(proc.cpu, mem_pct(proc, app.memory.total));
    let cpu = format!("{:>6.1}% ", proc.cpu);
    let mem = format!("{:>8} ", format::format_bytes(proc.mem_bytes));
    let indent = "  ";
    let prefix_len = head.len() + cpu.len() + mem.len() + indent.len();
    let cmd_width = (width as usize).saturating_sub(prefix_len);

    let mut spans = vec![
        Span::styled(head, Style::default().fg(colors.base)),
        Span::styled(cpu, Style::default().fg(colors.cpu)),
        Span::styled(mem, Style::default().fg(colors.mem)),
        Span::raw(indent),
    ];
    spans.extend(command_spans(proc, app.show_full_command, cmd_width));
    process_line(spans, selected)
}
