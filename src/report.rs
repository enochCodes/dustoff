//! Machine-readable output, so an AI agent (or a script) can read a scan
//! without scraping the terminal report.
//!
//! Hand-rolled on purpose: the shape is small and fixed, and it keeps a JSON
//! library out of a program whose pitch is being light.

use crate::rules::{Act, Risk};
use crate::scan::Item;
use crate::util::Disk;

/// Escape a string as a JSON string literal, quotes included.
pub fn string(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn action(a: Act) -> &'static str {
    match a {
        Act::Dir => "remove_dir",
        Act::Clear => "clear_contents",
        Act::Each => "remove_each",
        Act::Item => "remove_item",
        Act::Advise => "advice",
        Act::Exec => "run_command",
    }
}

/// An item is in the recommended set when `--clean` would pick it.
pub fn recommended(it: &Item) -> bool {
    it.deletable() && it.risk <= Risk::Rebuildable
}

/// Render a whole scan as one JSON document.
pub fn scan(items: &[Item], disk: Disk, version: &str, platform: &str) -> String {
    let total: u64 = items
        .iter()
        .filter(|i| !i.advisory())
        .map(|i| i.bytes)
        .sum();
    let rec: u64 = items
        .iter()
        .filter(|i| recommended(i))
        .map(|i| i.bytes)
        .sum();

    let mut out = String::new();
    out.push_str("{\n");
    out.push_str(&format!("  \"version\": {},\n", string(version)));
    out.push_str(&format!("  \"platform\": {},\n", string(platform)));
    out.push_str(&format!(
        "  \"disk\": {{\"total\": {}, \"used\": {}, \"free\": {}}},\n",
        disk.total, disk.used, disk.free
    ));
    out.push_str(&format!("  \"total_bytes\": {total},\n"));
    out.push_str(&format!("  \"recommended_bytes\": {rec},\n"));
    out.push_str("  \"items\": [");

    for (n, it) in items.iter().enumerate() {
        out.push_str(if n == 0 { "\n" } else { ",\n" });
        let path = if it.advisory() || it.runs_command() {
            "null".to_string()
        } else {
            string(&it.path.display().to_string())
        };
        let command = if it.runs_command() {
            let args: Vec<String> = it.argv.iter().map(|a| string(a)).collect();
            format!("[{}]", args.join(", "))
        } else if it.advisory() {
            string(it.hint)
        } else {
            "null".to_string()
        };
        let blocked = match &it.blocked {
            Some(r) => string(r),
            None => "null".to_string(),
        };
        out.push_str(&format!(
            "    {{\"category\": {}, \"label\": {}, \"risk\": {}, \"action\": {}, \
             \"path\": {}, \"bytes\": {}, \"files\": {}, \"recommended\": {}, \
             \"blocked\": {}, \"command\": {}}}",
            string(it.cat.title()),
            string(it.label),
            string(it.risk.label()),
            string(action(it.act)),
            path,
            it.bytes,
            it.files,
            recommended(it),
            blocked,
            command,
        ));
    }
    out.push_str(if items.is_empty() { "]\n" } else { "\n  ]\n" });
    out.push_str("}\n");
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::Cat;
    use std::path::PathBuf;

    fn item(path: &str, bytes: u64, act: Act, risk: Risk) -> Item {
        Item {
            cat: Cat::Dev,
            label: "Test \"cache\"",
            detail: "",
            hint: "",
            risk,
            act,
            path: PathBuf::from(path),
            bytes,
            files: 3,
            selected: false,
            blocked: None,
            argv: &[],
        }
    }

    #[test]
    fn escapes_quotes_backslashes_and_control_characters() {
        assert_eq!(string("a\"b"), r#""a\"b""#);
        assert_eq!(string(r"C:\Users\x"), r#""C:\\Users\\x""#);
        assert_eq!(string("a\nb\tc"), r#""a\nb\tc""#);
        assert_eq!(string("\u{1}"), r#""\u0001""#);
    }

    #[test]
    fn scan_document_has_the_documented_shape() {
        let items = vec![
            item(r"C:\Users\u\cache", 2048, Act::Dir, Risk::Safe),
            item("/home/u/models", 9000, Act::Each, Risk::Careful),
        ];
        let disk = Disk {
            total: 100,
            used: 60,
            free: 40,
        };
        let j = scan(&items, disk, "0.3.0", "windows");
        assert!(j.contains(r#""version": "0.3.0""#));
        assert!(j.contains(r#""disk": {"total": 100, "used": 60, "free": 40}"#));
        assert!(j.contains(r#""total_bytes": 11048"#));
        // Only the safe item is in the recommended set.
        assert!(j.contains(r#""recommended_bytes": 2048"#));
        assert!(j.contains(r#""path": "C:\\Users\\u\\cache""#));
        assert!(j.contains(r#""label": "Test \"cache\"""#));
        assert!(j.contains(r#""recommended": false"#));
    }

    #[test]
    fn empty_scan_is_still_valid_json() {
        let j = scan(&[], Disk::default(), "0.3.0", "linux");
        assert!(j.contains(r#""items": []"#));
        assert!(j.trim_end().ends_with('}'));
    }

    #[test]
    fn blocked_items_report_the_reason_and_are_never_recommended() {
        let mut it = item("/home/u/.ssh", 10, Act::Dir, Risk::Safe);
        it.blocked = Some("protected location (.ssh)".into());
        let j = scan(&[it], Disk::default(), "0.3.0", "linux");
        assert!(j.contains(r#""blocked": "protected location (.ssh)""#));
        assert!(j.contains(r#""recommended": false"#));
    }
}
