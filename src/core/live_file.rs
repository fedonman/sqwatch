use std::{
    fmt,
    fs::File,
    io::{self, Read, Seek},
    path::PathBuf,
    thread,
    time::Duration,
};

use crossbeam::{
    channel::{Receiver, RecvError, SendError, Sender, after, never, unbounded},
    select,
};
use notify::{RecursiveMode, Watcher, event::ModifyKind};

type StreamResult = Result<LogChunk, MonitorError>;

/// What changed in the watched file since the last message.
#[derive(Debug, PartialEq)]
pub enum LogChunk {
    /// The file was read from the start, so this replaces what is shown.
    Replace(String),
    /// Text appended to the file since the last message.
    Append(String),
}

impl LogChunk {
    pub fn apply_to(self, content: &mut String) {
        match self {
            LogChunk::Replace(text) => *content = text,
            LogChunk::Append(text) => content.push_str(&text),
        }
    }
}

pub enum MonitorError {
    Watcher(notify::Error),
    File(io::Error),
}

impl fmt::Display for MonitorError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            MonitorError::Watcher(err) => write!(f, "Watcher error: {}", err),
            MonitorError::File(err) => write!(f, "Read error: {}", err),
        }
    }
}

pub enum MonitorMsg {
    WatchPath(Option<PathBuf>),
}

pub struct LiveFileMonitor {
    channel: Sender<MonitorMsg>,
    tracked_path: Option<PathBuf>,
}

/// One pane's subscription to one file. Replacing it drops both the watch
/// and any unread updates, including errors from the previous file.
pub(crate) struct FileSubscription {
    _monitor: LiveFileMonitor,
    pub updates: Receiver<StreamResult>,
}

impl FileSubscription {
    pub fn new(path: PathBuf, poll_interval: Duration) -> Self {
        let (tx, updates) = unbounded();
        let mut monitor = LiveFileMonitor::new(tx, poll_interval);
        monitor.set_file_path(Some(path));
        Self {
            _monitor: monitor,
            updates,
        }
    }
}

struct FileObserver {
    output: Sender<StreamResult>,
    inbox: Receiver<MonitorMsg>,
    pending_path: Option<PathBuf>,
    watched: Option<PathBuf>,
    poll_interval: Duration,
}

struct IncrementalReader {
    sink: Sender<io::Result<LogChunk>>,
    notify_rx: Receiver<()>,
    target: PathBuf,
    poll_interval: Duration,
    /// The start of a character cut off by the end of the last read, which
    /// the next read completes.
    partial: Vec<u8>,
    offset: u64,
    #[cfg(unix)]
    identity: Option<(u64, u64)>,
    /// The next read starts from the beginning of the file and replaces what
    /// the pane shows instead of adding to it.
    replace: bool,
}

impl FileObserver {
    fn create(
        output: Sender<StreamResult>,
        inbox: Receiver<MonitorMsg>,
        poll_interval: Duration,
    ) -> Self {
        FileObserver {
            output,
            inbox,
            pending_path: None,
            watched: None,
            poll_interval,
        }
    }

    fn event_loop(&mut self) -> Result<(), RecvError> {
        let (fs_tx, fs_rx) = unbounded();
        let mut watcher =
            match notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
                let Ok(ev) = res else { return };
                if let notify::EventKind::Modify(ModifyKind::Data(_)) = ev.kind {
                    let _ = fs_tx.send(ev.paths);
                }
            }) {
                Ok(w) => w,
                Err(e) => {
                    // No watcher (e.g. inotify limits on a login node): report it
                    // and end the observer cleanly instead of panicking the thread.
                    let _ = self.output.send(Err(MonitorError::Watcher(e)));
                    return Ok(());
                }
            };

        let (mut content_tx, mut content_rx) = unbounded::<io::Result<LogChunk>>();
        let (mut notify_tx, mut notify_rx) = unbounded::<()>();

        loop {
            // Only a missing log needs a timer. The inbox stays live while we
            // wait, so a new selection replaces any outstanding retry.
            let retry = if self.pending_path.is_some() {
                after(self.poll_interval)
            } else {
                never()
            };
            select! {
                recv(self.inbox) -> msg => {
                    let MonitorMsg::WatchPath(new_path) = msg?;
                    self.pending_path = new_path;
                    (content_tx, content_rx) = unbounded();
                    (notify_tx, notify_rx) = unbounded();

                    if let Some(old) = self.watched.take() {
                        let _ = watcher.unwatch(&old);
                    }
                    if self.pending_path.is_none() {
                        let _ = content_tx.send(Ok(LogChunk::Replace(String::new())));
                    }
                }
                recv(retry) -> _ => {}
                recv(fs_rx) -> _ => {
                    let _ = notify_tx.send(());
                    continue;
                }
                recv(content_rx) -> msg => {
                    if let Ok(inner) = msg {
                        let _ = self.output.send(inner.map_err(MonitorError::File));
                    }
                    continue;
                }
            }

            let Some(path) = self.pending_path.take() else {
                continue;
            };
            match watcher.watch(&path, RecursiveMode::NonRecursive) {
                Ok(()) => {
                    self.watched = Some(path.clone());
                    let tx = content_tx.clone();
                    let rx = notify_rx.clone();
                    let interval = self.poll_interval;
                    thread::spawn(move || {
                        IncrementalReader::create(tx, rx, path, interval).read_loop()
                    });
                }
                // The log may have appeared since watch() failed.
                Err(e) if matches!(e.kind, notify::ErrorKind::PathNotFound) || !path.exists() => {
                    self.pending_path = Some(path);
                }
                Err(e) => {
                    let _ = self.output.send(Err(MonitorError::Watcher(e)));
                }
            }
        }
    }
}

impl IncrementalReader {
    fn create(
        sink: Sender<io::Result<LogChunk>>,
        notify_rx: Receiver<()>,
        target: PathBuf,
        poll_interval: Duration,
    ) -> Self {
        IncrementalReader {
            sink,
            notify_rx,
            target,
            poll_interval,
            partial: Vec::new(),
            offset: 0,
            #[cfg(unix)]
            identity: None,
            replace: true,
        }
    }

    fn read_loop(&mut self) -> Result<(), ()> {
        loop {
            self.read_new_content().map_err(|_| ())?;
            select! {
                recv(self.notify_rx) -> msg => {
                    msg.map_err(|_| ())?;
                }
                default(self.poll_interval) => {}
            }
        }
    }

    /// Send what the file gained since the last read. Nothing is sent when it
    /// has not changed.
    fn read_new_content(&mut self) -> Result<(), SendError<io::Result<LogChunk>>> {
        let result = File::open(&self.target).and_then(|mut fh| {
            // A rotated log can already be as long as the previous one. Check
            // the identity of the open file in case the path changes again.
            let metadata = fh.metadata()?;
            #[cfg(unix)]
            let rotated = {
                use std::os::unix::fs::MetadataExt;
                let id = (metadata.dev(), metadata.ino());
                self.identity.replace(id).is_some_and(|prev| prev != id)
            };
            #[cfg(not(unix))]
            let rotated = false;

            if rotated || metadata.len() < self.offset {
                self.offset = 0;
                self.partial.clear();
                self.replace = true;
            }
            self.offset = fh.seek(io::SeekFrom::Start(self.offset))?;
            let mut bytes = self.partial.clone();
            self.offset += fh.read_to_end(&mut bytes)? as u64;
            Ok(self.decode_lossy(&bytes))
        });
        let chunk = match result {
            Ok(text) if self.replace => {
                self.replace = false;
                LogChunk::Replace(text)
            }
            Ok(text) if text.is_empty() => return Ok(()),
            Ok(text) => LogChunk::Append(text),
            Err(e) => {
                // The error replaces the pane, so the next good read starts over.
                self.offset = 0;
                self.partial.clear();
                self.replace = true;
                return self.sink.send(Err(e));
            }
        };
        self.sink.send(Ok(chunk))
    }

    /// Decode `bytes` with U+FFFD in place of anything that is not UTF-8, so
    /// one bad byte in a log does not fail every read after it. A character
    /// cut off at the end is held back rather than replaced.
    fn decode_lossy(&mut self, bytes: &[u8]) -> String {
        self.partial.clear();
        let mut text = String::with_capacity(bytes.len());
        let mut chunks = bytes.utf8_chunks().peekable();
        while let Some(chunk) = chunks.next() {
            text.push_str(chunk.valid());
            let invalid = chunk.invalid();
            if invalid.is_empty() {
                continue;
            }
            let cut_off = chunks.peek().is_none()
                && std::str::from_utf8(invalid).is_err_and(|e| e.error_len().is_none());
            if cut_off {
                self.partial.extend_from_slice(invalid);
            } else {
                text.push(char::REPLACEMENT_CHARACTER);
            }
        }
        text
    }
}

impl LiveFileMonitor {
    pub fn new(output: Sender<StreamResult>, poll_interval: Duration) -> Self {
        let (tx, rx) = unbounded();
        let mut observer = FileObserver::create(output, rx, poll_interval);
        thread::spawn(move || observer.event_loop());

        Self {
            channel: tx,
            tracked_path: None,
        }
    }

    pub fn set_file_path(&mut self, path: Option<PathBuf>) {
        if self.tracked_path != path {
            self.tracked_path = path.clone();
            let _ = self.channel.send(MonitorMsg::WatchPath(path));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crossbeam::channel::RecvTimeoutError;
    use std::{
        env, fs,
        io::Write,
        path::Path,
        sync::atomic::{AtomicU32, Ordering},
    };

    /// A file in the temp directory that removes itself when the test ends.
    struct TempLog(PathBuf);

    impl TempLog {
        fn with(contents: &str) -> Self {
            static COUNTER: AtomicU32 = AtomicU32::new(0);
            let n = COUNTER.fetch_add(1, Ordering::Relaxed);
            let path =
                env::temp_dir().join(format!("sqwatch-tail-{}-{}.log", std::process::id(), n));
            fs::write(&path, contents).unwrap();
            TempLog(path)
        }

        fn rewrite(&self, contents: impl AsRef<[u8]>) {
            fs::write(&self.0, contents).unwrap();
        }
    }

    impl Drop for TempLog {
        fn drop(&mut self) {
            let _ = fs::remove_file(&self.0);
        }
    }

    /// A reader wired up for direct `read_new_content` calls; the notify channel
    /// is only read by `read_loop`, which these tests do not run.
    fn reader_for(path: &Path) -> (IncrementalReader, Receiver<io::Result<LogChunk>>) {
        let (sink, out) = unbounded();
        let (_, notify_rx) = unbounded();
        let reader = IncrementalReader::create(
            sink,
            notify_rx,
            path.to_path_buf(),
            Duration::from_millis(10),
        );
        (reader, out)
    }

    fn replace(text: &str) -> LogChunk {
        LogChunk::Replace(text.to_string())
    }

    fn append(text: &str) -> LogChunk {
        LogChunk::Append(text.to_string())
    }

    #[test]
    fn reads_appended_content_incrementally() {
        let log = TempLog::with("line one\n");
        let (mut reader, out) = reader_for(&log.0);

        reader.read_new_content().unwrap();
        assert_eq!(out.recv().unwrap().unwrap(), replace("line one\n"));

        log.rewrite("line one\nline two\n");
        reader.read_new_content().unwrap();
        assert_eq!(out.recv().unwrap().unwrap(), append("line two\n"));
    }

    #[test]
    fn an_unchanged_file_sends_nothing() {
        let log = TempLog::with("some output\n");
        let (mut reader, out) = reader_for(&log.0);

        reader.read_new_content().unwrap();
        assert_eq!(out.recv().unwrap().unwrap(), replace("some output\n"));

        reader.read_new_content().unwrap();
        reader.read_new_content().unwrap();
        assert!(out.try_recv().is_err());
    }

    #[cfg(unix)]
    #[test]
    fn a_larger_rotated_log_replaces_the_pane_then_resumes_appending() {
        let log = TempLog::with("old\n");
        let (mut reader, out) = reader_for(&log.0);
        reader.read_new_content().unwrap();
        assert_eq!(out.try_recv().unwrap().unwrap(), replace("old\n"));

        let next = TempLog::with("new\nmore\n");
        fs::rename(&next.0, &log.0).unwrap();
        reader.read_new_content().unwrap();
        assert_eq!(out.try_recv().unwrap().unwrap(), replace("new\nmore\n"));

        log.rewrite("new\nmore\ndone\n");
        reader.read_new_content().unwrap();
        assert_eq!(out.try_recv().unwrap().unwrap(), append("done\n"));
    }

    #[cfg(unix)]
    #[test]
    fn a_same_length_rotated_log_discards_partial_utf8() {
        let log = TempLog::with("");
        log.rewrite(b"caf\xC3");
        let (mut reader, out) = reader_for(&log.0);
        reader.read_new_content().unwrap();
        assert_eq!(out.try_recv().unwrap().unwrap(), replace("caf"));

        let next = TempLog::with("new\n");
        fs::rename(&next.0, &log.0).unwrap();
        reader.read_new_content().unwrap();
        assert_eq!(out.try_recv().unwrap().unwrap(), replace("new\n"));
    }

    #[test]
    fn truncated_file_replaces_the_buffer_instead_of_repeating_it() {
        let log = TempLog::with("line one\nline two\nline three\n");
        let (mut reader, out) = reader_for(&log.0);

        reader.read_new_content().unwrap();
        assert_eq!(
            out.recv().unwrap().unwrap(),
            replace("line one\nline two\nline three\n")
        );

        log.rewrite("RESTARTED\n");
        reader.read_new_content().unwrap();
        assert_eq!(out.recv().unwrap().unwrap(), replace("RESTARTED\n"));
    }

    #[test]
    fn an_emptied_file_empties_the_pane() {
        let log = TempLog::with("some output\n");
        let (mut reader, out) = reader_for(&log.0);

        reader.read_new_content().unwrap();
        assert_eq!(out.recv().unwrap().unwrap(), replace("some output\n"));

        log.rewrite("");
        reader.read_new_content().unwrap();
        assert_eq!(out.recv().unwrap().unwrap(), replace(""));
    }

    #[test]
    fn the_first_read_after_an_error_replaces_the_pane() {
        let log = TempLog::with("line one\n");
        let (mut reader, out) = reader_for(&log.0);

        reader.read_new_content().unwrap();
        assert_eq!(out.recv().unwrap().unwrap(), replace("line one\n"));

        fs::remove_file(&log.0).unwrap();
        reader.read_new_content().unwrap();
        assert!(out.recv().unwrap().is_err());

        log.rewrite("line one\nline two\n");
        reader.read_new_content().unwrap();
        assert_eq!(
            out.recv().unwrap().unwrap(),
            replace("line one\nline two\n")
        );
    }

    #[test]
    fn a_byte_that_is_not_utf8_is_replaced_and_reading_goes_on() {
        let log = TempLog::with("hello\n");
        let (mut reader, out) = reader_for(&log.0);

        reader.read_new_content().unwrap();
        assert_eq!(out.recv().unwrap().unwrap(), replace("hello\n"));

        log.rewrite(b"hello\n\xFF\nworld\n");
        reader.read_new_content().unwrap();
        assert_eq!(out.recv().unwrap().unwrap(), append("\u{FFFD}\nworld\n"));

        log.rewrite(b"hello\n\xFF\nworld\nagain\n");
        reader.read_new_content().unwrap();
        assert_eq!(out.recv().unwrap().unwrap(), append("again\n"));
    }

    #[test]
    fn a_character_split_across_reads_is_kept_whole() {
        let log = TempLog::with("");
        let (mut reader, out) = reader_for(&log.0);

        // "é" is 0xC3 0xA9; the first read ends between the two bytes.
        log.rewrite(b"caf\xC3");
        reader.read_new_content().unwrap();
        assert_eq!(out.recv().unwrap().unwrap(), replace("caf"));

        log.rewrite("café\n");
        reader.read_new_content().unwrap();
        assert_eq!(out.recv().unwrap().unwrap(), append("é\n"));
    }

    fn watch_missing_log() -> (TempLog, LiveFileMonitor, Receiver<StreamResult>) {
        let pending = TempLog::with("");
        fs::remove_file(&pending.0).unwrap();
        let (sink, out) = unbounded();
        let mut monitor = LiveFileMonitor::new(sink, Duration::from_millis(10));
        monitor.set_file_path(Some(pending.0.clone()));
        assert!(matches!(
            out.recv_timeout(Duration::from_millis(50)),
            Err(RecvTimeoutError::Timeout)
        ));
        (pending, monitor, out)
    }

    fn next_chunk(out: &Receiver<StreamResult>) -> LogChunk {
        out.recv_timeout(Duration::from_secs(2))
            .unwrap()
            .unwrap_or_else(|err| panic!("{err}"))
    }

    #[test]
    fn late_file_cannot_replace_a_new_selection() {
        let (pending, mut monitor, out) = watch_missing_log();
        let selected = TempLog::with("selected job\n");
        monitor.set_file_path(Some(selected.0.clone()));
        assert_eq!(next_chunk(&out), replace("selected job\n"));

        pending.rewrite("obsolete job\n");
        assert!(matches!(
            out.recv_timeout(Duration::from_millis(150)),
            Err(RecvTimeoutError::Timeout)
        ));
        File::options()
            .append(true)
            .open(&selected.0)
            .unwrap()
            .write_all(b"more output\n")
            .unwrap();
        assert_eq!(next_chunk(&out), append("more output\n"));
    }

    #[test]
    fn late_file_cannot_restart_a_cleared_pane() {
        let (pending, mut monitor, out) = watch_missing_log();
        monitor.set_file_path(None);
        assert_eq!(next_chunk(&out), replace(""));

        pending.rewrite("obsolete job\n");
        assert!(matches!(
            out.recv_timeout(Duration::from_millis(150)),
            Err(RecvTimeoutError::Timeout)
        ));
    }

    #[test]
    fn dropping_a_monitor_stops_waiting_for_a_missing_file() {
        let (_pending, monitor, out) = watch_missing_log();
        drop(monitor);
        assert!(matches!(
            out.recv_timeout(Duration::from_secs(2)),
            Err(RecvTimeoutError::Disconnected)
        ));
    }

    #[test]
    fn a_selected_missing_file_is_read_when_it_appears() {
        let (pending, _monitor, out) = watch_missing_log();
        let started = TempLog::with("started job\n");
        fs::rename(&started.0, &pending.0).unwrap();
        assert_eq!(next_chunk(&out), replace("started job\n"));
    }
}
