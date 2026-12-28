use color_eyre::Result;
use crossterm::{
    cursor::Show,
    event::{DisableMouseCapture, EnableMouseCapture},
    execute,
    terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode},
};
use ratatui::{Terminal, backend::CrosstermBackend};
use std::{ffi::OsStr, io};

use sqwatch::dashboard::Dashboard;

const USAGE: &str = concat!(
    env!("CARGO_PKG_DESCRIPTION"),
    "

Usage: sqwatch [OPTIONS]

Options:
  -h, --help     Print help
  -V, --version  Print version
"
);

/// Restore the terminal to its normal state. Safe to call more than once.
fn restore_terminal() {
    let _ = disable_raw_mode();
    let _ = execute!(
        io::stdout(),
        LeaveAlternateScreen,
        DisableMouseCapture,
        Show
    );
}

/// Restores the terminal when dropped, so a normal return, an error, or a
/// panic all leave the shell usable instead of stuck in raw mode.
struct TerminalGuard;

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        restore_terminal();
    }
}

fn reject_argument(arg: &OsStr) -> ! {
    eprint!(
        "sqwatch: unrecognized argument '{}'\n\n{}",
        arg.to_string_lossy(),
        USAGE
    );
    std::process::exit(2);
}

fn main() -> Result<()> {
    // Answer or reject any argument before the terminal is touched, so
    // `--help` and `--version` print a string instead of opening the UI.
    let mut args = std::env::args_os().skip(1);
    if let Some(arg) = args.next() {
        let output = match arg.to_str() {
            Some("-h" | "--help") => USAGE,
            Some("-V" | "--version") => concat!("sqwatch ", env!("CARGO_PKG_VERSION"), "\n"),
            _ => reject_argument(&arg),
        };
        if let Some(extra) = args.next() {
            reject_argument(&extra);
        }
        print!("{output}");
        return Ok(());
    }

    color_eyre::install()?;

    // Chain a terminal restore in front of color_eyre's panic hook so a panic
    // never leaves the user in the alternate screen with raw mode enabled.
    let previous_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        restore_terminal();
        previous_hook(info);
    }));

    // Build the dashboard, which runs the startup SLURM queries, before the
    // terminal is claimed: a slow or failing query then leaves a normal
    // terminal, where Ctrl+C works and the error can be read.
    let mut app = match Dashboard::new() {
        Ok(app) => app,
        Err(err) => {
            eprintln!("{}", err);
            std::process::exit(1);
        }
    };

    enable_raw_mode()?;
    execute!(io::stdout(), EnterAlternateScreen, EnableMouseCapture)?;
    let _guard = TerminalGuard;

    let term_backend = CrosstermBackend::new(io::stdout());
    let mut terminal = Terminal::new(term_backend)?;

    let outcome = app.run(&mut terminal);

    // Restore before printing any error so the report is readable.
    drop(_guard);

    if let Err(err) = outcome {
        eprintln!("{}", err);
        std::process::exit(1);
    }

    Ok(())
}
