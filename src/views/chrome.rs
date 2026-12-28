use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Style},
    text::{Line, Span},
    widgets::{Block, Paragraph, Wrap},
};

use crate::dashboard::FocusWidget;
use crate::views::filter_tree::SIDEBAR_WIDTH;
use crate::views::theme::{THEME, Theme};
use crate::views::widget_selector::{VisibleWidgets, WidgetKind};

// 51 cells for the default fields, four gaps, two borders and the selection marker.
pub(crate) const MIN_TABLE_WIDTH: u16 = 60;

pub(crate) fn table_width(available: u16, percent: Option<u16>) -> u16 {
    // Let panels shrink first, keeping a strip for them even on tiny screens.
    let panel_min = (available / 3).min(12);
    let percent = percent.unwrap_or(50).clamp(10, 90);
    let requested = (u32::from(available) * u32::from(percent) / 100) as u16;
    requested.max(MIN_TABLE_WIDTH).min(available - panel_min)
}

pub struct FrameLayout {
    pub titlebar: Rect,
    pub sidebar: Option<Rect>,
    pub table: Rect,
    pub right_widgets: Vec<(WidgetKind, Rect)>,
    pub bottom_widgets: Vec<(WidgetKind, Rect)>,
    pub statusbar: Rect,
}

pub fn build_frame(frame: &mut Frame, widgets: &VisibleWidgets) -> FrameLayout {
    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(10),
            Constraint::Length(3),
        ])
        .split(frame.area());

    let titlebar = rows[0];
    let statusbar = rows[2];
    let content = rows[1];

    // Split off sidebar if visible
    let (sidebar, remaining) = if widgets.filters {
        let cols = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Length(SIDEBAR_WIDTH), Constraint::Min(10)])
            .split(content);
        (Some(cols[0]), cols[1])
    } else {
        (None, content)
    };

    let all_panels = widgets.visible_panel_widgets();

    // No panel widgets: table uses all remaining space
    if all_panels.is_empty() {
        return FrameLayout {
            titlebar,
            sidebar,
            table: remaining,
            right_widgets: Vec::new(),
            bottom_widgets: Vec::new(),
            statusbar,
        };
    }

    let total = all_panels.len();

    // Right column holds the first N widgets (up to 3), overflow goes to left column.
    let right_count = total.min(3);
    let overflow_count = total - right_count;

    let width = table_width(remaining.width, widgets.table_percent);
    let [left_col, right_col] =
        Layout::horizontal([Constraint::Length(width), Constraint::Fill(1)]).areas(remaining);

    // Split right column equally among its widgets
    let right_constraints: Vec<Constraint> = (0..right_count)
        .map(|_| Constraint::Ratio(1, right_count as u32))
        .collect();
    let right_parts = Layout::default()
        .direction(Direction::Vertical)
        .constraints(right_constraints)
        .split(right_col);

    // Right column: positions A, B, C (top to bottom)
    let right_widgets: Vec<(WidgetKind, Rect)> = all_panels[..right_count]
        .iter()
        .cloned()
        .zip(right_parts.iter().copied())
        .collect();

    // No overflow: table uses the whole left column
    if overflow_count == 0 {
        return FrameLayout {
            titlebar,
            sidebar,
            table: left_col,
            right_widgets,
            bottom_widgets: Vec::new(),
            statusbar,
        };
    }

    // Cap overflow so the table always keeps at least one row.
    let overflow_count = overflow_count.min(right_count.saturating_sub(1));

    // Split left column into the same grid as the right column.
    // Table spans the top rows, overflow widgets fill bottom rows.
    let table_rows = right_count - overflow_count;
    let left_constraints: Vec<Constraint> = (0..right_count)
        .map(|_| Constraint::Ratio(1, right_count as u32))
        .collect();
    let left_parts = Layout::default()
        .direction(Direction::Vertical)
        .constraints(left_constraints)
        .split(left_col);

    // Table spans the top rows
    let table_rect = if table_rows == 1 {
        left_parts[0]
    } else {
        let first = left_parts[0];
        let last = left_parts[table_rows - 1];
        Rect {
            x: first.x,
            y: first.y,
            width: first.width,
            height: last.y + last.height - first.y,
        }
    };

    // Overflow widgets fill bottom rows of left column.
    // Positions D, E (bottom to top): the last overflow widget sits at the
    // bottom row, the second-to-last above it, etc.
    let overflow = &all_panels[right_count..right_count + overflow_count];
    let bottom_widgets: Vec<(WidgetKind, Rect)> = overflow
        .iter()
        .rev()
        .zip(left_parts[table_rows..].iter().copied())
        .map(|(kind, rect)| (kind.clone(), rect))
        .collect();

    FrameLayout {
        titlebar,
        sidebar,
        table: table_rect,
        right_widgets,
        bottom_widgets,
        statusbar,
    }
}

/// The mascot's head from `assets/logo.svg`, one character per pixel. Each
/// titlebar row draws two pixel rows with half blocks.
const LOGO: [&str; 6] = [
    ".ff......ff.",
    "fppffffffppf",
    ".kkkffffkkk.",
    ".ktkkkkkktk.",
    ".kkkfmmfkkk.",
    "...fmnnmf...",
];
const LOGO_WIDTH: u16 = 12;

/// The logo colour for a pixel, or `None` where the bar shows through.
fn logo_color(pixel: u8) -> Option<Color> {
    match pixel {
        b'f' => Some(Color::Rgb(163, 156, 184)), // fur
        b'p' => Some(Color::Rgb(240, 165, 194)), // inner ear
        b'k' => Some(Color::Rgb(93, 87, 117)),   // binoculars
        b't' => Some(Color::Rgb(45, 212, 191)),  // lenses
        b'm' => Some(Color::Rgb(205, 198, 222)), // muzzle
        b'n' => Some(Color::Rgb(244, 114, 182)), // nose
        _ => None,
    }
}

/// One cell holding two logo pixels, the top one as the foreground of an
/// upper half block and the bottom one as its background.
fn logo_cell(top: u8, bottom: u8, bar_bg: Color) -> Span<'static> {
    match (logo_color(top), logo_color(bottom)) {
        (None, None) => Span::styled(" ", Style::default().bg(bar_bg)),
        (None, Some(bottom)) => Span::styled("\u{2584}", Style::default().fg(bottom).bg(bar_bg)),
        (Some(top), bottom) => Span::styled(
            "\u{2580}",
            Style::default().fg(top).bg(bottom.unwrap_or(bar_bg)),
        ),
    }
}

fn logo_lines(bar_bg: Color) -> Vec<Line<'static>> {
    LOGO.chunks(2)
        .map(|pair| {
            pair[0]
                .bytes()
                .zip(pair[1].bytes())
                .map(|(top, bottom)| logo_cell(top, bottom, bar_bg))
                .collect()
        })
        .collect()
}

pub fn render_titlebar(frame: &mut Frame, area: Rect, username: &str, flash: Option<&str>) {
    render_titlebar_with_theme(frame, area, username, flash, &THEME);
}

fn render_titlebar_with_theme(
    frame: &mut Frame,
    area: Rect,
    username: &str,
    flash: Option<&str>,
    theme: &Theme,
) {
    let bar_style = Style::default().bg(theme.bar_bg);

    // Fill background
    frame.render_widget(Block::default().style(bar_style), area);

    // The logo needs separate foreground and background colors for its two pixels per cell.
    let mut text_x = area.x + 2;
    if theme.colors {
        let logo_area = Rect {
            x: text_x,
            y: area.y,
            width: LOGO_WIDTH,
            height: area.height,
        }
        .intersection(area);
        frame.render_widget(Paragraph::new(logo_lines(theme.bar_bg)), logo_area);
        text_x = logo_area.right() + 1;
    }

    let mid_y = area.y + area.height / 2;
    let row = Rect {
        x: text_x,
        y: mid_y,
        width: area.right().saturating_sub(text_x),
        height: 1,
    };

    // Left side: brand + optional flash
    let mut left_spans = vec![
        Span::styled("sqwatch ", bar_style.fg(theme.accent).bold()),
        Span::styled("- SLURM Queue Watcher ", bar_style.fg(theme.label)),
    ];

    if let Some(msg) = flash {
        left_spans.push(Span::styled(" \u{2502} ", bar_style.fg(theme.dim_text)));
        left_spans.push(Span::styled(msg, bar_style.fg(theme.flash)));
    }

    let left = Line::from(left_spans);
    let user_text = format!("  {}  ", username);
    // Give long notices the space beside the logo so the username can't
    // overwrite the error at the end of a message.
    if let Some(msg) = flash
        && (left.width() + user_text.len() > usize::from(row.width) || msg.contains('\n'))
    {
        let notice = Paragraph::new(msg)
            .style(bar_style.fg(theme.flash))
            .wrap(Wrap { trim: true });
        let height = notice.line_count(row.width).min(usize::from(area.height)) as u16;
        let y = area.y + (area.height - height) / 2;
        frame.render_widget(notice, Rect { y, height, ..row });
        return;
    }

    let widget = Paragraph::new(left).style(bar_style);
    frame.render_widget(widget, row);

    // Right-aligned user info
    let user_width = user_text.len() as u16;
    if row.width > user_width + 2 {
        let user_area = Rect {
            x: row.x + row.width - user_width,
            y: mid_y,
            width: user_width,
            height: 1,
        };
        let user_widget = Paragraph::new(Line::from(vec![Span::styled(
            user_text,
            bar_style.fg(theme.username),
        )]))
        .style(bar_style);
        frame.render_widget(user_widget, user_area);
    }
}

pub fn render_statusbar(
    frame: &mut Frame,
    area: Rect,
    counts: [Option<u64>; 3],
    focus: &FocusWidget,
    editing_filter: bool,
) {
    let bar_style = Style::default().bg(THEME.bar_bg);

    // Fill background
    frame.render_widget(Block::default().style(bar_style), area);

    // Vertically center content on the middle row
    let mid_y = area.y + area.height / 2;
    let row = Rect {
        x: area.x,
        y: mid_y,
        width: area.width,
        height: 1,
    };

    // Global bindings
    let mut bindings: Vec<(&str, &str)> = vec![
        ("Esc", "Quit"),
        ("Tab", "Focus"),
        ("\u{2191}\u{2193}", "Navigation"),
        ("Ctrl+W", "Widgets"),
        ("?", "Help"),
    ];

    // Context-specific bindings per focused widget
    match focus {
        FocusWidget::Table => {
            bindings.push(("Ctrl+C", "Columns"));
        }
        FocusWidget::Sidebar => {
            if editing_filter {
                bindings.clear();
                bindings.push(("Esc", "Discard"));
                bindings.push(("Enter", "Apply"));
            } else {
                bindings.push(("Enter", "Edit/Toggle"));
            }
            bindings.push(("Ctrl+S", "Save"));
        }
        FocusWidget::Script
        | FocusWidget::Stdout
        | FocusWidget::Stderr
        | FocusWidget::Custom(_) => {
            bindings.push(("PgUp/Dn", "Scroll"));
            bindings.push(("Ctrl+C", "Copy"));
        }
    }

    let mut spans: Vec<Span> = vec![Span::styled("  ", bar_style)];
    for (k, desc) in &bindings {
        spans.push(Span::styled(*k, bar_style.fg(THEME.accent)));
        spans.push(Span::styled(
            format!(" {} ", desc),
            bar_style.fg(THEME.label),
        ));
    }

    let widget = Paragraph::new(Line::from(spans)).style(bar_style);
    frame.render_widget(widget, row);

    // Right-aligned stats
    let [pending, running, other] = counts.map(|n| n.map_or_else(|| "?".into(), |n| n.to_string()));
    let stat_text = format!("  P:{pending}  R:{running}  O:{other}  ");
    let stat_width = stat_text.len() as u16;
    if row.width > stat_width + 2 {
        let stat_area = Rect {
            x: row.x + row.width - stat_width,
            y: mid_y,
            width: stat_width,
            height: 1,
        };
        let stat_spans = vec![
            Span::styled("  ", bar_style),
            Span::styled(format!("P:{pending}"), bar_style.fg(THEME.pending)),
            Span::styled("  ", bar_style),
            Span::styled(format!("R:{running}"), bar_style.fg(THEME.running)),
            Span::styled("  ", bar_style),
            Span::styled(format!("O:{other}"), bar_style.fg(THEME.completed)),
            Span::styled("  ", bar_style),
        ];
        let stat_widget = Paragraph::new(Line::from(stat_spans)).style(bar_style);
        frame.render_widget(stat_widget, stat_area);
    }
}

pub fn popup_rect(parent: Rect, pct_w: u16, pct_h: u16) -> Rect {
    let vert = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage((100 - pct_h) / 2),
            Constraint::Percentage(pct_h),
            Constraint::Percentage((100 - pct_h) / 2),
        ])
        .split(parent);

    Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage((100 - pct_w) / 2),
            Constraint::Percentage(pct_w),
            Constraint::Percentage((100 - pct_w) / 2),
        ])
        .split(vert[1])[1]
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::{Terminal, backend::TestBackend, buffer::Buffer};

    fn titlebar(width: u16, height: u16) -> Buffer {
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        terminal
            .draw(|f| render_titlebar_with_theme(f, f.area(), "alice", None, &Theme::colored()))
            .unwrap();
        terminal.backend().buffer().clone()
    }

    fn row(buf: &Buffer, y: u16) -> String {
        (0..buf.area.width).map(|x| buf[(x, y)].symbol()).collect()
    }

    #[test]
    fn every_logo_row_is_logo_width_pixels() {
        for line in LOGO {
            assert_eq!(line.len(), LOGO_WIDTH as usize, "{:?}", line);
        }
    }

    #[test]
    fn the_logo_fills_the_bar_and_the_name_follows_it() {
        let buf = titlebar(60, 3);
        assert!(
            row(&buf, 0).starts_with("  ▄▀▀▄▄▄▄▄▄▀▀▄ "),
            "{:?}",
            row(&buf, 0)
        );
        assert!(
            row(&buf, 1).starts_with("   ▀▀▀▀▀▀▀▀▀▀  sqwatch - SLURM Queue Watcher"),
            "{:?}",
            row(&buf, 1)
        );
        assert!(row(&buf, 1).ends_with("  alice  "), "{:?}", row(&buf, 1));
        assert!(
            row(&buf, 2).starts_with("   ▀▀▀▀▀▀▀▀▀▀  "),
            "{:?}",
            row(&buf, 2)
        );
    }

    #[test]
    fn a_narrow_or_short_bar_clips_the_logo() {
        for width in 1..20 {
            for height in 1..=3 {
                titlebar(width, height);
            }
        }
    }
}
