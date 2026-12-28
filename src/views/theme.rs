use std::sync::LazyLock;

use ratatui::style::Color;

pub(crate) static THEME: LazyLock<Theme> = LazyLock::new(Theme::detect);

/// Color defaults to Reset, so the default palette leaves terminal colors alone.
#[derive(Default)]
pub(crate) struct Theme {
    pub colors: bool,
    pub accent: Color,
    pub bar_bg: Color,
    pub popup_bg: Color,
    pub dim_border: Color,
    pub dim_text: Color,
    pub text: Color,
    pub label: Color,
    pub heading: Color,
    pub highlight: Color,
    pub flash: Color,
    pub username: Color,
    pub key: Color,
    pub checked: Color,
    pub unchecked: Color,
    pub input: Color,
    pub custom_dim: Color,

    pub accent_script: Color,
    pub accent_stdout: Color,
    pub accent_stderr: Color,
    pub accent_custom: Color,
    pub accent_sidebar: Color,
    pub accent_table: Color,

    pub header_bg: Color,
    pub marked_text: Color,
    pub row_highlight_bg: Color,

    pub pending: Color,
    pub running: Color,
    pub completed: Color,
    pub error: Color,
    pub cancelled: Color,
    pub suspended: Color,
    pub unknown: Color,
}

impl Theme {
    fn detect() -> Self {
        if std::env::var_os("NO_COLOR").is_some_and(|value| !value.is_empty()) {
            Self::default()
        } else {
            Self::colored()
        }
    }

    pub(crate) fn colored() -> Self {
        Self {
            colors: true,
            accent: Color::Rgb(200, 120, 255),
            bar_bg: Color::Rgb(22, 22, 40),
            popup_bg: Color::Rgb(15, 15, 30),
            dim_border: Color::Rgb(60, 60, 85),
            dim_text: Color::DarkGray,
            text: Color::Rgb(200, 200, 210),
            label: Color::Rgb(170, 170, 190),
            heading: Color::Rgb(200, 170, 240),
            highlight: Color::White,
            flash: Color::Rgb(255, 200, 80),
            username: Color::Green,
            key: Color::Rgb(120, 200, 255),
            checked: Color::Rgb(80, 200, 255),
            unchecked: Color::Rgb(140, 140, 140),
            input: Color::Rgb(220, 200, 130),
            custom_dim: Color::Rgb(120, 100, 160),

            accent_script: Color::Rgb(80, 200, 220),
            accent_stdout: Color::Rgb(80, 210, 150),
            accent_stderr: Color::Rgb(230, 100, 100),
            accent_custom: Color::Rgb(180, 130, 255),
            accent_sidebar: Color::Rgb(255, 180, 80),
            accent_table: Color::Magenta,

            header_bg: Color::Rgb(25, 15, 40),
            marked_text: Color::Rgb(15, 12, 25),
            row_highlight_bg: Color::Rgb(40, 30, 65),

            pending: Color::Rgb(255, 170, 50),
            running: Color::Rgb(50, 210, 170),
            completed: Color::Rgb(120, 140, 180),
            error: Color::Rgb(230, 70, 70),
            cancelled: Color::Rgb(200, 180, 50),
            suspended: Color::Rgb(180, 130, 255),
            unknown: Color::Rgb(180, 180, 180),
        }
    }
}
