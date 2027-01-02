use crossbeam::channel::{Receiver, unbounded};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::{
    Frame,
    layout::Rect,
    style::{Color, Modifier, Style},
    text::{Line, Span, Text},
    widgets::{Block, BorderType, Borders, Paragraph, Wrap},
};
use regex::Regex;
use std::process::Command;
use std::sync::LazyLock;
use std::thread;

use crate::backend::commands::JobDetail;
use crate::views::theme::THEME;

static ANSI_ESCAPE_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\x1B\[([0-9;]*)m").unwrap());

pub struct ScriptWidget {
    pub job_id: Option<String>,
    pub job_name: Option<String>,
    pub body: String,
    pub scroll_pos: usize,
    max_scroll: usize,
    pub path: Option<String>,
    pub has_bat: bool,
    content_rx: Option<Receiver<String>>,
    loading: bool,
}

impl Default for ScriptWidget {
    fn default() -> Self {
        Self::new()
    }
}

impl ScriptWidget {
    pub fn new() -> Self {
        Self {
            job_id: None,
            job_name: None,
            body: String::new(),
            scroll_pos: 0,
            max_scroll: 0,
            path: None,
            has_bat: detect_bat(),
            content_rx: None,
            loading: false,
        }
    }

    pub fn switch_job(&mut self, id: String, label: String) {
        self.job_id = Some(id);
        self.job_name = Some(label);
        self.path = None;
        self.body.clear();
        self.scroll_pos = 0;
        self.max_scroll = 0;
        self.loading = true;
        self.content_rx = None;
    }

    /// The detail can arrive before the first frame supplies the pane width.
    pub fn set_detail(&mut self, detail: &JobDetail) {
        if self.job_id.is_none() {
            return;
        }
        if self.path == detail.command && (self.path.is_some() || !self.loading) {
            return;
        }
        // Discard any result still on its way from the previous command.
        self.content_rx = None;
        self.path.clone_from(&detail.command);
        self.scroll_pos = 0;
        self.max_scroll = 0;
        self.body.clear();
        self.loading = self.path.is_some();
        if !self.loading {
            self.body = "No script found for this job. Maybe it's wrapped".into();
        }
    }

    fn spawn_load(&mut self, script_path: String, width: u16) {
        let has_bat = self.has_bat;
        let (tx, rx) = unbounded();
        self.content_rx = Some(rx);

        thread::spawn(move || {
            let content = if has_bat {
                run_bat(&script_path, width).unwrap_or_else(|| {
                    std::fs::read_to_string(&script_path)
                        .unwrap_or_else(|_| format!("Failed to read: {}", script_path))
                })
            } else {
                std::fs::read_to_string(&script_path)
                    .unwrap_or_else(|_| format!("Failed to read script from path: {}", script_path))
            };
            let _ = tx.send(content);
        });
    }

    pub fn poll_updates(&mut self) {
        if let Some(rx) = &self.content_rx
            && let Ok(text) = rx.try_recv()
        {
            self.body = text;
            self.loading = false;
            self.content_rx = None;
        }
    }

    pub fn scroll_up(&mut self) {
        self.scroll_pos = self.scroll_pos.saturating_sub(1);
    }

    pub fn scroll_down(&mut self) {
        self.scroll_pos = self.scroll_pos.saturating_add(1).min(self.max_scroll);
    }

    pub fn page_up(&mut self) {
        self.scroll_pos = self.scroll_pos.saturating_sub(10);
    }

    pub fn page_down(&mut self) {
        self.scroll_pos = self.scroll_pos.saturating_add(10).min(self.max_scroll);
    }

    pub fn ensure_job(&mut self, job_id: &str, job_name: &str) {
        if self.job_id.as_deref() == Some(job_id) {
            return;
        }
        self.switch_job(job_id.to_string(), job_name.to_string());
    }

    pub fn clear_job(&mut self) {
        self.job_id = None;
        self.job_name = None;
        self.body.clear();
        self.scroll_pos = 0;
        self.max_scroll = 0;
        self.loading = false;
        self.content_rx = None;
    }

    pub fn render_inline(&mut self, frame: &mut Frame, area: Rect, focused: bool) {
        let border_color = if focused {
            THEME.accent_script
        } else {
            THEME.dim_border
        };

        let block = Block::default()
            .title(" Script ")
            .borders(Borders::ALL)
            .border_type(if focused {
                BorderType::Double
            } else {
                BorderType::Rounded
            })
            .border_style(Style::default().fg(border_color));

        if self.job_id.is_none() {
            let placeholder = Paragraph::new("Select a job to view its script")
                .style(Style::default().fg(THEME.dim_text))
                .block(block);
            frame.render_widget(placeholder, area);
            return;
        }

        if self.loading && self.body.is_empty() {
            // Size bat's grid once per job. A resize takes effect on the next job switch.
            let width = block.inner(area).width;
            if width > 0
                && self.content_rx.is_none()
                && let Some(path) = &self.path
            {
                self.spawn_load(path.clone(), width);
            }
            let placeholder = Paragraph::new("Loading script...")
                .style(Style::default().fg(THEME.dim_text))
                .block(block);
            frame.render_widget(placeholder, area);
            return;
        }

        let inner = block.inner(area);
        let widget = Paragraph::new(self.build_display_text()).wrap(Wrap { trim: false });
        // Measure the wrapped text before adding the block so borders don't count as rows.
        let max_scroll = widget
            .line_count(inner.width)
            .saturating_sub(usize::from(inner.height))
            .min(usize::from(u16::MAX));
        let scroll_pos = self.scroll_pos.min(max_scroll);
        frame.render_widget(widget.block(block).scroll((scroll_pos as u16, 0)), area);
        self.max_scroll = max_scroll;
        self.scroll_pos = scroll_pos;
    }

    pub fn handle_key(&mut self, key: KeyEvent) {
        match (key.modifiers, key.code) {
            (_, KeyCode::Up) => self.scroll_up(),
            (_, KeyCode::Down) => self.scroll_down(),
            (_, KeyCode::PageUp) | (KeyModifiers::CONTROL, KeyCode::Char('u')) => self.page_up(),
            (_, KeyCode::PageDown) | (KeyModifiers::CONTROL, KeyCode::Char('d')) => {
                self.page_down()
            }
            _ => {}
        }
    }

    fn build_display_text(&self) -> Text<'_> {
        if self.has_bat {
            return Text::from(ansi_to_spans(&self.body, THEME.colors));
        }

        let lines: Vec<&str> = self.body.lines().collect();
        let num_width = lines.len().to_string().len() + 1;

        let numbered: Vec<Line> = lines
            .iter()
            .enumerate()
            .map(|(i, text)| {
                Line::from(vec![
                    Span::styled(
                        format!("{:>w$} ", i + 1, w = num_width - 1),
                        Style::default().fg(THEME.dim_text),
                    ),
                    Span::raw(*text),
                ])
            })
            .collect();

        Text::from(numbered)
    }
}

fn run_bat(path: &str, width: u16) -> Option<String> {
    let result = Command::new("bat")
        .arg("--style=numbers,grid")
        .arg("--decorations=always")
        .arg(if THEME.colors {
            "--color=always"
        } else {
            "--color=never"
        })
        .arg(format!("--terminal-width={width}"))
        .arg("--")
        .arg(path)
        .output();

    match result {
        Ok(out) if out.status.success() => Some(String::from_utf8_lossy(&out.stdout).into_owned()),
        _ => None,
    }
}

fn ansi_to_spans(text: &str, colors: bool) -> Vec<Line<'_>> {
    let mut output = Vec::new();
    let mut style = Style::default();

    for line in text.lines() {
        let mut spans = Vec::new();
        let mut cursor = 0;

        for cap in ANSI_ESCAPE_RE.captures_iter(line) {
            let whole = cap.get(0).unwrap();
            let codes = cap.get(1).unwrap();

            if whole.start() > cursor {
                spans.push(Span::styled(&line[cursor..whole.start()], style));
            }

            if colors {
                style = apply_ansi_codes(codes.as_str(), style);
            }
            cursor = whole.end();
        }

        if cursor < line.len() {
            let tail = &line[cursor..];
            if !tail.is_empty() {
                spans.push(Span::styled(tail, style));
            }
        }

        style = Style::default();

        if spans.is_empty() {
            output.push(Line::default());
        } else {
            output.push(Line::from(spans));
        }
    }

    output
}

fn apply_ansi_codes(codes_str: &str, mut style: Style) -> Style {
    let mut it = codes_str.split(';');

    while let Some(seg) = it.next() {
        match seg {
            "" | "0" => style = Style::default(),
            "1" => style = style.add_modifier(Modifier::BOLD),
            "3" => style = style.add_modifier(Modifier::ITALIC),
            "4" => style = style.add_modifier(Modifier::UNDERLINED),
            "38" | "48" => {
                let mode = it.next();
                let mut byte = || it.next()?.parse::<u8>().ok();
                let color = match mode {
                    Some("5") => byte().map(Color::Indexed),
                    Some("2") => match (byte(), byte(), byte()) {
                        (Some(r), Some(g), Some(b)) => Some(Color::Rgb(r, g, b)),
                        _ => None,
                    },
                    _ => None,
                };
                if let Some(color) = color {
                    style = if seg == "38" {
                        style.fg(color)
                    } else {
                        style.bg(color)
                    };
                }
            }
            "39" => style.fg = None,
            "49" => style.bg = None,
            s if s.len() <= 3 && s.starts_with("3") => {
                if let Ok(n) = s[1..].parse::<u8>() {
                    style = style.fg(Color::Indexed(n));
                }
            }
            s if s.len() <= 3 && s.starts_with("9") => {
                if let Ok(n) = s[1..].parse::<u8>() {
                    style = style.fg(Color::Indexed(n + 8));
                }
            }
            s if s.len() <= 3 && s.starts_with("4") && s != "48" => {
                if let Ok(n) = s[1..].parse::<u8>() {
                    style = style.bg(Color::Indexed(n));
                }
            }
            s if s.len() <= 4 && s.starts_with("10") => {
                if let Ok(n) = s[2..].parse::<u8>() {
                    style = style.bg(Color::Indexed(n + 8));
                }
            }
            _ => {}
        }
    }

    style
}

fn detect_bat() -> bool {
    Command::new("which")
        .arg("bat")
        .output()
        .map(|o| o.status.success())
        .unwrap_or_else(|_| {
            Command::new("where")
                .arg("bat")
                .output()
                .map(|o| o.status.success())
                .unwrap_or(false)
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::{Terminal, backend::TestBackend};

    fn render(w: &mut ScriptWidget, width: u16, height: u16) -> Vec<String> {
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        terminal
            .draw(|f| w.render_inline(f, f.area(), true))
            .unwrap();
        let buffer = terminal.backend().buffer();
        (1..height - 1)
            .map(|y| {
                let row: String = (1..width - 1).map(|x| buffer[(x, y)].symbol()).collect();
                row.trim_end().to_owned()
            })
            .collect()
    }

    #[test]
    fn bat_colors_can_mix_indexed_and_rgb_channels() {
        let lines = ansi_to_spans(
            "\x1b[38;2;98;114;164;48;5;12mtext\x1b[38;5;42;48;2;1;2;3m!\x1b[0m.",
            true,
        );
        let spans = &lines[0].spans;
        assert_eq!(spans[0].style.fg, Some(Color::Rgb(98, 114, 164)));
        assert_eq!(spans[0].style.bg, Some(Color::Indexed(12)));
        assert_eq!(spans[1].style.fg, Some(Color::Indexed(42)));
        assert_eq!(spans[1].style.bg, Some(Color::Rgb(1, 2, 3)));
        assert_eq!(spans[2].style, Style::default());
    }

    #[test]
    fn down_reaches_the_last_command_and_widening_the_pane_clamps_the_offset() {
        let mut w = ScriptWidget::new();
        w.job_id = Some("77".into());
        w.has_bat = false;
        w.body = format!(
            "#!/bin/sh\nsrun train {}\necho DONE\n",
            "--dataset=sample ".repeat(30)
        );
        render(&mut w, 20, 10);
        for _ in 0..50 {
            w.scroll_down();
        }
        assert_eq!(render(&mut w, 20, 10).last().unwrap(), "3 echo DONE");

        assert_eq!(render(&mut w, 120, 10)[0], "1 #!/bin/sh");
        assert_eq!(w.scroll_pos, 0);
    }

    #[test]
    fn paging_a_short_script_keeps_both_lines_visible() {
        let mut w = ScriptWidget::new();
        w.job_id = Some("77".into());
        w.has_bat = false;
        w.body = "#!/bin/sh\necho DONE\n".into();
        render(&mut w, 20, 10);
        for key in [
            KeyEvent::new(KeyCode::PageDown, KeyModifiers::NONE),
            KeyEvent::new(KeyCode::Char('d'), KeyModifiers::CONTROL),
        ] {
            w.handle_key(key);
            assert_eq!(w.scroll_pos, 0);
            assert_eq!(&render(&mut w, 20, 10)[..2], ["1 #!/bin/sh", "2 echo DONE"]);
        }
    }

    #[test]
    fn changing_jobs_resets_the_scroll_limit() {
        let mut w = ScriptWidget::new();
        w.job_id = Some("77".into());
        w.has_bat = true;
        w.body = "\x1b[31mcommand\x1b[0m\n".repeat(12);
        render(&mut w, 10, 4);
        w.page_down();
        assert_eq!(w.scroll_pos, 10);
        render(&mut w, 10, 12);
        assert_eq!(w.scroll_pos, 2);

        w.switch_job("78".into(), "next".into());
        w.page_down();
        assert_eq!(w.scroll_pos, 0);
    }

    #[test]
    fn a_long_script_stops_scrolling_where_the_pane_can_draw() {
        let mut w = ScriptWidget::new();
        w.job_id = Some("77".into());
        w.has_bat = false;
        w.body = "line\n".repeat(70_000);
        render(&mut w, 20, 10);
        let ceiling = usize::from(u16::MAX);

        w.scroll_pos = ceiling - 5;
        w.page_down();
        assert_eq!(w.scroll_pos, ceiling);
        w.scroll_down();
        assert_eq!(w.scroll_pos, ceiling);

        w.scroll_up();
        assert_eq!(w.scroll_pos, ceiling - 1);
    }
}
