use chrono::Local;
use std::sync::{Arc, Mutex};
use std::collections::VecDeque;
use std::io::Write;

#[derive(Clone, Debug)]
pub struct LogEntry {
    pub timestamp: String,
    pub level: LogLevel,
    pub message: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogLevel { Info, Warn, Error, Success, Cmd }

const MAX_LOG_ENTRIES: usize = 5000;

#[derive(Default, Clone)]
pub struct Logger {
    inner: Arc<Mutex<VecDeque<LogEntry>>>,
    file: Arc<Mutex<Option<std::fs::File>>>,
}

impl Logger {
    pub fn new() -> Self {
        let dir = dirs::data_local_dir()
            .unwrap_or_else(|| std::env::current_dir().unwrap())
            .join("BananaOptimizer");
        let _ = std::fs::create_dir_all(&dir);
        let file = std::fs::OpenOptions::new()
            .create(true).append(true)
            .open(dir.join("banana-optimizer.log")).ok();
        Self { inner: Arc::new(Mutex::new(VecDeque::with_capacity(MAX_LOG_ENTRIES))), file: Arc::new(Mutex::new(file)) }
    }

    pub fn log(&self, level: LogLevel, msg: impl Into<String>) {
        let entry = LogEntry {
            timestamp: Local::now().format("%H:%M:%S%.3f").to_string(),
            level,
            message: msg.into(),
        };
        let mut q = self.inner.lock().unwrap();
        if q.len() >= MAX_LOG_ENTRIES { q.pop_front(); }
        q.push_back(entry.clone());
        if let Ok(mut f) = self.file.lock() {
            if let Some(ref mut file) = *f {
                let _ = writeln!(file, "[{}] {:?} {}", entry.timestamp, entry.level, entry.message);
            }
        }
    }

    pub fn info(&self, m: impl Into<String>) { self.log(LogLevel::Info, m); }
    pub fn warn(&self, m: impl Into<String>) { self.log(LogLevel::Warn, m); }
    pub fn error(&self, m: impl Into<String>) { self.log(LogLevel::Error, m); }
    pub fn success(&self, m: impl Into<String>) { self.log(LogLevel::Success, m); }
    pub fn cmd(&self, m: impl Into<String>) { self.log(LogLevel::Cmd, m); }

    pub fn drain(&self) -> Vec<LogEntry> {
        self.inner.lock().unwrap().drain(..).collect()
    }
    pub fn snapshot(&self) -> Vec<LogEntry> {
        self.inner.lock().unwrap().iter().cloned().collect()
    }
}

pub static LOGGER: std::sync::LazyLock<Arc<Logger>> = std::sync::LazyLock::new(|| Arc::new(Logger::new()));

pub fn init_logger() {
    // sem tracing; usa apenas LOGGER direto
}

impl Write for Logger {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        if let Ok(s) = std::str::from_utf8(buf) {
            self.info(s.trim_end());
        }
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> { Ok(()) }
}