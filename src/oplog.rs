//! An append-only record of what dustoff actually removed.
//!
//! A cleaner that deletes things should be able to say afterwards what it
//! deleted. One tab-separated line per removal:
//! `unix_seconds  mode  bytes  label  path`.
//!
//! Best effort by design: failing to write the log never fails a clean. Set
//! `DUSTOFF_NO_OPLOG=1` to turn it off.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::scan::{Mode, Outcome};
use crate::util::home;

/// Where the log lives: `~/.config/dustoff/operations.log` on every platform.
pub fn path() -> PathBuf {
    home()
        .join(".config")
        .join("dustoff")
        .join("operations.log")
}

fn disabled() -> bool {
    std::env::var_os("DUSTOFF_NO_OPLOG").is_some_and(|v| !v.is_empty() && v != "0")
}

fn mode_name(mode: Mode) -> &'static str {
    match mode {
        Mode::Dry => "dry",
        Mode::Trash => "trash",
        Mode::Permanent => "permanent",
    }
}

/// One log line. Tabs and newlines inside a field would break the format, so
/// they become spaces.
pub fn line(secs: u64, mode: Mode, bytes: u64, label: &str, path: &str) -> String {
    let clean = |s: &str| s.replace(['\t', '\n', '\r'], " ");
    format!(
        "{secs}\t{}\t{bytes}\t{}\t{}",
        mode_name(mode),
        clean(label),
        clean(path)
    )
}

/// Record everything a purge removed. A dry run records nothing.
pub fn record(mode: Mode, out: &Outcome) {
    if mode == Mode::Dry || disabled() || out.done.is_empty() {
        return;
    }
    let p = path();
    if let Some(dir) = p.parent() {
        if fs::create_dir_all(dir).is_err() {
            return;
        }
    }
    let Ok(mut f) = OpenOptions::new().create(true).append(true).open(&p) else {
        return;
    };
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    for d in &out.done {
        let _ = writeln!(
            f,
            "{}",
            line(secs, mode, d.bytes, d.label, &d.path.display().to_string())
        );
    }
}

/// The last `n` lines of the log, oldest first.
pub fn tail(n: usize) -> Vec<String> {
    let Ok(text) = fs::read_to_string(path()) else {
        return vec![];
    };
    let all: Vec<&str> = text.lines().collect();
    all[all.len().saturating_sub(n)..]
        .iter()
        .map(|s| s.to_string())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_has_five_tab_separated_fields() {
        let l = line(
            1_700_000_000,
            Mode::Trash,
            2048,
            "Go build cache",
            "/h/go-build",
        );
        let f: Vec<&str> = l.split('\t').collect();
        assert_eq!(
            f,
            [
                "1700000000",
                "trash",
                "2048",
                "Go build cache",
                "/h/go-build"
            ]
        );
    }

    #[test]
    fn tabs_and_newlines_in_fields_cannot_forge_extra_lines_or_columns() {
        let l = line(
            1,
            Mode::Permanent,
            1,
            "a\tb",
            "/x\n999\tpermanent\t1\tevil\t/y",
        );
        assert_eq!(
            l.lines().count(),
            1,
            "a newline must not start a new record"
        );
        assert_eq!(l.split('\t').count(), 5);
    }
}
