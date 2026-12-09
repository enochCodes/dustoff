//! The only module that decides whether a path may be touched.
//!
//! Everything destructive in this program routes through [`vet`]. The rule
//! catalog is data and could be wrong; this is the backstop that assumes it is.

use std::path::{Component, Path, PathBuf};
use std::sync::OnceLock;

use crate::util::home;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    Allow,
    Deny(String),
}

impl Verdict {
    pub fn is_allow(&self) -> bool {
        matches!(self, Verdict::Allow)
    }
    pub fn reason(&self) -> Option<&str> {
        match self {
            Verdict::Deny(r) => Some(r),
            Verdict::Allow => None,
        }
    }
}

/// Path fragments that are never deletable, matched case-insensitively anywhere
/// in the path. Credentials, keys, and the folders that hold a person's actual
/// work. A cache rule that wanders into one of these is a bug, and this catches it.
const NEVER: &[&str] = &[
    "/.ssh",
    "/.gnupg",
    "/.pgp",
    "/.aws",
    "/.kube",
    "/.netrc",
    "/.authinfo",
    "/.password-store",
    "/.mcp-auth",
    "/library/keychains",
    "/keychain",
    "/credentials",
    "/.credentials.json",
    "/.config/gh/hosts.yml",
    "/.docker/config.json",
    "/.gitconfig",
    "/.git-credentials",
    "/.npmrc",
    "/.pypirc",
    "/.cargo/credentials",
    "/library/mobile documents",
    "/library/application support/addressbook",
    "/library/application support/com.apple.sharedfilelist",
    "/library/calendars",
    "/library/messages",
    "/library/mail/v10/mailboxes",
    "/library/photos",
    "/.gnupg",
    "/.local/share/keyrings",
    // Windows: DPAPI master keys, the credential vault, certificates, and the
    // per-user registry hive. Paths are lowercased and `\` becomes `/` first.
    "/appdata/roaming/microsoft/credentials",
    "/appdata/local/microsoft/credentials",
    "/appdata/roaming/microsoft/protect",
    "/appdata/roaming/microsoft/crypto",
    "/appdata/roaming/microsoft/systemcertificates",
    "/appdata/roaming/gnupg",
    "/appdata/roaming/github cli",
    "/ntuser.dat",
    "id_rsa",
    "id_ed25519",
    ".pem",
    ".p12",
    ".keystore",
    ".jks",
];

/// Directories under $HOME that hold the user's own files. A rule may only reach
/// inside these for narrowly-typed finders (specific extensions, specific names),
/// never for a whole-directory delete.
const USER_DATA_ROOTS: &[&str] = &[
    "Documents",
    "Desktop",
    "Pictures",
    "Movies",
    "Music",
    "Public",
    "Applications",
    "Library/Keychains",
    "Videos",
    "OneDrive",
    "Saved Games",
    "Contacts",
];

/// Check one path against every rail. Returns the reason on refusal so the UI
/// can show it rather than silently dropping the item.
///
/// `min_depth` is how many components below $HOME a path must sit. Deleting
/// needs 2 (`~/Library/Caches/x`, never `~/Library`); merely *searching* a
/// directory for typed matches needs only 1 (`~/Downloads`).
fn vet_inner(path: &Path, min_depth: usize) -> Verdict {
    let deny = |m: &str| Verdict::Deny(m.to_string());

    if path.as_os_str().is_empty() {
        return deny("empty path");
    }
    if !path.is_absolute() {
        return deny("not an absolute path");
    }

    // No `..` anywhere. We never resolve traversal; we refuse it.
    if path.components().any(|c| matches!(c, Component::ParentDir)) {
        return deny("contains '..'");
    }

    let home = home();
    // A path with no parent is a filesystem root: `/`, or `C:\` on Windows.
    if home.as_os_str().is_empty() || home.parent().is_none() {
        return deny("home directory could not be determined");
    }

    // Never the roots themselves.
    if path == home || path.parent().is_none() {
        return deny("refusing to target a root directory");
    }
    #[cfg(unix)]
    for top in [
        "/System",
        "/usr",
        "/bin",
        "/sbin",
        "/etc",
        "/var",
        "/Applications",
    ] {
        if path == Path::new(top) {
            return deny("refusing to target a system directory");
        }
    }

    // Containment: only inside $HOME or, on macOS, a mounted volume. Windows
    // has no equivalent: other drives are never scanned.
    let in_home = path.starts_with(&home);
    #[cfg(unix)]
    let in_volumes = path.starts_with("/Volumes") && path.components().count() > 3;
    #[cfg(not(unix))]
    let in_volumes = false;
    if !in_home && !in_volumes {
        #[cfg(unix)]
        return deny("outside $HOME and /Volumes");
        #[cfg(not(unix))]
        return deny("outside the user profile");
    }

    // Depth guard: `~/Library` or `~/.cargo` alone is too coarse to delete.
    if in_home {
        let depth = path
            .strip_prefix(&home)
            .map(|r| r.components().count())
            .unwrap_or(0);
        if depth < min_depth {
            return deny("too close to $HOME — needs a more specific path");
        }
    }

    // Normalise separators so one set of fragments covers every platform.
    let lower = path.to_string_lossy().to_lowercase().replace('\\', "/");
    for frag in NEVER {
        if lower.contains(frag) {
            return deny(&format!(
                "protected location ({})",
                frag.trim_start_matches('/')
            ));
        }
    }

    if let Some(p) = protected_by(path, protected_list()) {
        return Verdict::Deny(format!(
            "protected by you ({})",
            crate::util::tilde(p).trim_end_matches('/')
        ));
    }

    Verdict::Allow
}

/// Where the user lists paths dustoff must never touch.
pub fn protect_file() -> PathBuf {
    home().join(".config").join("dustoff").join("protect.txt")
}

/// Parse a protect list: one path per line, `~/` allowed, `#` starts a comment.
/// Anything that is not absolute once expanded is ignored rather than guessed at.
pub fn parse_protect(text: &str) -> Vec<PathBuf> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(crate::util::expand)
        .filter(|p| p.is_absolute())
        .collect()
}

fn protected_list() -> &'static [PathBuf] {
    static LIST: OnceLock<Vec<PathBuf>> = OnceLock::new();
    LIST.get_or_init(|| {
        std::fs::read_to_string(protect_file())
            .map(|t| parse_protect(&t))
            .unwrap_or_default()
    })
}

/// The protected entry that blocks `path`, if any. Blocks in both directions:
/// a path inside a protected one, and a path that *contains* a protected one,
/// since deleting a folder would delete what the user asked to keep.
pub fn protected_by<'a>(path: &Path, list: &'a [PathBuf]) -> Option<&'a PathBuf> {
    list.iter()
        .find(|p| path.starts_with(p) || p.starts_with(path))
}

/// Vet a path for deletion.
pub fn vet(path: &Path) -> Verdict {
    vet_inner(path, 2)
}

/// Stricter variant for whole-directory removal: additionally refuses anything
/// inside the user's own document folders, however the rule phrased it.
pub fn vet_dir(path: &Path) -> Verdict {
    let v = vet(path);
    if !v.is_allow() {
        return v;
    }
    let home = home();
    for root in USER_DATA_ROOTS {
        let r = home.join(root);
        if path == r || path.starts_with(&r) {
            return Verdict::Deny(format!("inside ~/{root} — your own files live there"));
        }
    }
    Verdict::Allow
}

/// Roots a typed finder (extensions, exact names) is allowed to search.
/// Deliberately broader than `vet_dir`: finding `*.dmg` in ~/Downloads is fine,
/// deleting ~/Downloads is not.
pub fn vet_search_root(path: &Path) -> Verdict {
    vet_inner(path, 1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn h(sub: &str) -> PathBuf {
        home().join(sub)
    }

    #[test]
    fn refuses_traversal_and_roots() {
        assert!(!vet(Path::new("relative/path")).is_allow());
        assert!(!vet(&h("Library/../.ssh")).is_allow());
        assert!(!vet(&home()).is_allow());
        assert!(!vet(Path::new("/")).is_allow());
        assert!(!vet(Path::new("/System")).is_allow());
    }

    #[test]
    fn refuses_secrets() {
        assert!(!vet(&h(".ssh/id_rsa")).is_allow());
        assert!(!vet(&h(".aws/credentials")).is_allow());
        assert!(!vet(&h("Library/Keychains/login.keychain-db")).is_allow());
        assert!(!vet(&h(".claude/.credentials.json")).is_allow());
        assert!(!vet(&h(".mcp-auth/tokens.json")).is_allow());
    }

    #[test]
    fn refuses_shallow_and_outside() {
        assert!(!vet(&h("Library")).is_allow());
        assert!(!vet(&h(".cargo")).is_allow());
        assert!(!vet(Path::new("/tmp/anything")).is_allow());
    }

    #[test]
    fn allows_real_caches() {
        assert!(vet(&h("Library/Caches/go-build")).is_allow());
        assert!(vet(&h(".cargo/registry/cache")).is_allow());
        assert!(vet(&h(".claude/statsig")).is_allow());
    }

    #[test]
    fn dir_delete_spares_user_folders() {
        assert!(vet_dir(&h("Documents/taxes")).reason().is_some());
        assert!(vet_dir(&h("Desktop/screenshots")).reason().is_some());
        assert!(vet_dir(&h("Library/Caches/go-build")).is_allow());
        // but a typed search may still look inside Downloads
        assert!(vet_search_root(&h("Downloads")).is_allow());
    }
}

#[cfg(all(test, windows))]
mod windows_tests {
    use super::*;
    use std::path::PathBuf;

    fn h(sub: &str) -> PathBuf {
        home().join(sub.replace('/', "\\"))
    }

    #[test]
    fn refuses_drive_roots_and_other_drives() {
        assert!(!vet(Path::new(r"C:\")).is_allow());
        assert!(!vet(Path::new(r"C:\Windows\Temp\x")).is_allow());
        assert!(!vet(Path::new(r"D:\data\cache")).is_allow());
    }

    #[test]
    fn refuses_windows_secrets() {
        assert!(!vet(&h("AppData/Roaming/Microsoft/Credentials/abc")).is_allow());
        assert!(!vet(&h("AppData/Roaming/Microsoft/Protect/S-1-5/key")).is_allow());
        assert!(!vet(&h("AppData/Roaming/GitHub CLI/hosts.yml")).is_allow());
        assert!(!vet(&h(".ssh/id_ed25519")).is_allow());
    }

    #[test]
    fn refuses_shallow_appdata_and_allows_caches() {
        assert!(!vet(&h("AppData")).is_allow());
        assert!(vet(&h("AppData/Local/go-build")).is_allow());
        assert!(vet_dir(&h("OneDrive/stuff")).reason().is_some());
        assert!(vet_dir(&h("Videos/clips")).reason().is_some());
    }
}

#[cfg(test)]
mod protect_tests {
    use super::*;

    fn list() -> Vec<PathBuf> {
        vec![
            home()
                .join(".cache")
                .join("huggingface")
                .join("hub")
                .join("models--org--keep"),
            home().join(".ollama").join("models"),
        ]
    }

    #[test]
    fn parses_comments_blanks_and_tilde_paths() {
        let p = parse_protect("# keep these\n\n~/keep-me\n   ~/spaced  \nrelative/ignored\n");
        assert_eq!(p, vec![home().join("keep-me"), home().join("spaced")]);
    }

    #[test]
    fn a_path_inside_a_protected_one_is_blocked() {
        let l = list();
        let inside = home()
            .join(".ollama")
            .join("models")
            .join("blobs")
            .join("sha256-x");
        assert!(protected_by(&inside, &l).is_some());
    }

    #[test]
    fn a_folder_containing_a_protected_path_is_blocked_too() {
        let l = list();
        // Clearing the whole hub would delete the model the user asked to keep.
        let parent = home().join(".cache").join("huggingface").join("hub");
        assert!(protected_by(&parent, &l).is_some());
    }

    #[test]
    fn unrelated_paths_are_not_blocked() {
        let l = list();
        let other = home()
            .join(".cache")
            .join("huggingface")
            .join("hub")
            .join("models--org--other");
        assert!(protected_by(&other, &l).is_none());
        assert!(protected_by(&home().join(".cache").join("go-build"), &l).is_none());
    }
}
