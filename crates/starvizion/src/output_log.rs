//! The Output Log: the last lines StarVizion logged through `tracing` (D19), kept for the drawer
//! (`docs/ui-layout.md`, Bottom Bar).
//!
//! Ownership: any thread that logs appends through [`OutputLogLayer`]; the render thread reads.
//! Each side holds the lock only to push one line or to draw the visible ones, never across I/O.

use std::collections::VecDeque;
use std::fmt::{self, Write as _};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

use tracing::field::{Field, Visit};
use tracing::{Event, Level, Subscriber};
use tracing_subscriber::layer::{Context, Layer};

/// How many lines the Output Log keeps; older ones are dropped.
const CAPACITY: usize = 1000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogLine {
    /// Time of day, UTC, `HH:MM:SS`, as the console shows it.
    pub time: String,
    pub level: Level,
    /// The message, then each field as `name=value`.
    pub text: String,
}

/// The shared lines. Cloning shares the same log.
#[derive(Debug, Clone, Default)]
pub struct OutputLog {
    lines: Arc<Mutex<VecDeque<LogLine>>>,
}

impl OutputLog {
    /// The lines, oldest first. Hold the guard only while drawing them.
    pub fn lines(&self) -> MutexGuard<'_, VecDeque<LogLine>> {
        self.lines.lock().unwrap_or_else(|poisoned| {
            // WHY: a thread that panicked while pushing a line leaves at worst one line half
            // written; the log is still worth showing.
            poisoned.into_inner()
        })
    }

    fn push(&self, line: LogLine) {
        let mut lines = self.lines();
        if lines.len() == CAPACITY {
            lines.pop_front();
        }
        lines.push_back(line);
    }

    pub fn layer(&self) -> OutputLogLayer {
        OutputLogLayer { log: self.clone() }
    }
}

/// A `tracing` layer that copies every event it sees into an [`OutputLog`].
pub struct OutputLogLayer {
    log: OutputLog,
}

impl<S: Subscriber> Layer<S> for OutputLogLayer {
    fn on_event(&self, event: &Event<'_>, _context: Context<'_, S>) {
        let mut text = TextVisitor::default();
        event.record(&mut text);
        self.log.push(LogLine {
            time: time_of_day(SystemTime::now()),
            level: *event.metadata().level(),
            text: text.finish(),
        });
    }
}

#[derive(Default)]
struct TextVisitor {
    message: String,
    fields: String,
}

impl TextVisitor {
    fn finish(self) -> String {
        if self.fields.is_empty() {
            return self.message;
        }
        format!("{}{}", self.message, self.fields)
    }
}

impl Visit for TextVisitor {
    fn record_str(&mut self, field: &Field, value: &str) {
        self.record_debug(field, &format_args!("{value}"));
    }

    fn record_debug(&mut self, field: &Field, value: &dyn fmt::Debug) {
        // WHY: writing to a String cannot fail.
        let _ = if field.name() == "message" {
            write!(self.message, "{value:?}")
        } else {
            write!(self.fields, " {}={value:?}", field.name())
        };
    }
}

fn time_of_day(now: SystemTime) -> String {
    let seconds = now
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
        % 86_400;
    format!(
        "{:02}:{:02}:{:02}",
        seconds / 3600,
        seconds / 60 % 60,
        seconds % 60
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    use tracing_subscriber::layer::SubscriberExt;

    fn logged(log_some: impl FnOnce()) -> Vec<LogLine> {
        let log = OutputLog::default();
        let subscriber = tracing_subscriber::registry().with(log.layer());
        tracing::subscriber::with_default(subscriber, log_some);
        log.lines().iter().cloned().collect()
    }

    #[test]
    fn a_line_has_its_message_fields_and_level() {
        let lines = logged(|| tracing::info!(name = "VKB", axes = 6, "device added"));
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].level, Level::INFO);
        assert_eq!(lines[0].text, "device added name=VKB axes=6");
    }

    #[test]
    fn the_oldest_lines_are_dropped_past_capacity() {
        let lines = logged(|| {
            for number in 0..CAPACITY + 2 {
                tracing::warn!("line {number}");
            }
        });
        assert_eq!(lines.len(), CAPACITY);
        assert_eq!(lines[0].text, "line 2");
    }

    #[test]
    fn time_of_day_is_utc_hours_minutes_seconds() {
        let time = UNIX_EPOCH + Duration::from_secs(3 * 86_400 + 19 * 3600 + 48 * 60 + 14);
        assert_eq!(time_of_day(time), "19:48:14");
    }
}
