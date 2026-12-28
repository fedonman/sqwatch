use crossterm::event::{self, Event as TermEvent, KeyEvent, MouseEvent};
use std::{
    io,
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

#[derive(Debug, Clone, Copy)]
pub enum Signal {
    Timer,
    Keyboard(KeyEvent),
    Mouse(MouseEvent),
    #[allow(dead_code)]
    TermResize(u16, u16),
}

#[derive(Debug, Clone, Copy)]
pub struct InputConfig {
    pub tick_interval: Duration,
    pub capture_mouse: bool,
}

impl Default for InputConfig {
    fn default() -> Self {
        Self {
            tick_interval: Duration::from_millis(250),
            capture_mouse: true,
        }
    }
}

pub struct InputLoop {
    pub rx: mpsc::Receiver<Signal>,
    /// Kept alive to prevent the worker thread from being detached.
    _worker: thread::JoinHandle<()>,
}

impl InputLoop {
    pub fn start(cfg: InputConfig) -> Self {
        Self::start_with_poll(cfg, event::poll)
    }

    fn start_with_poll(cfg: InputConfig, poll: fn(Duration) -> io::Result<bool>) -> Self {
        // The worker owns the only sender so its exit disconnects the dashboard.
        let (sender, rx) = mpsc::channel();
        let worker = thread::spawn(move || {
            let interval = cfg.tick_interval;
            let mut prev_tick = Instant::now();

            loop {
                let remaining = interval
                    .checked_sub(prev_tick.elapsed())
                    .unwrap_or(Duration::ZERO);

                let ready = match poll(remaining) {
                    Ok(ready) => ready,
                    Err(_) => break,
                };
                if ready {
                    let ev = match event::read() {
                        Ok(ev) => ev,
                        Err(_) => break,
                    };
                    let signal = match ev {
                        TermEvent::Key(k) => Some(Signal::Keyboard(k)),
                        TermEvent::Mouse(m) if cfg.capture_mouse => Some(Signal::Mouse(m)),
                        TermEvent::Resize(w, h) => Some(Signal::TermResize(w, h)),
                        _ => None,
                    };
                    if let Some(sig) = signal
                        && sender.send(sig).is_err()
                    {
                        break;
                    }
                }

                if prev_tick.elapsed() >= interval {
                    if sender.send(Signal::Timer).is_err() {
                        break;
                    }
                    prev_tick = Instant::now();
                }
            }
        });

        Self {
            rx,
            _worker: worker,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn poll_error_disconnects_receiver() {
        let input = InputLoop::start_with_poll(InputConfig::default(), |_| {
            Err(io::Error::other("terminal closed"))
        });

        assert!(matches!(
            input.rx.recv_timeout(Duration::from_secs(2)),
            Err(mpsc::RecvTimeoutError::Disconnected)
        ));
        input._worker.join().unwrap();
    }

    #[test]
    fn idle_terminal_keeps_sending_timers() {
        let cfg = InputConfig {
            tick_interval: Duration::from_millis(1),
            ..InputConfig::default()
        };
        let input = InputLoop::start_with_poll(cfg, |timeout| {
            thread::sleep(timeout);
            Ok(false)
        });

        for _ in 0..2 {
            assert!(matches!(
                input.rx.recv_timeout(Duration::from_secs(2)),
                Ok(Signal::Timer)
            ));
        }
        drop(input.rx);
        input._worker.join().unwrap();
    }
}
