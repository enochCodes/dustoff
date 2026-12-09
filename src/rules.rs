//! The catalog: what counts as junk, where it lives, and how risky it is to remove.
//!
//! Entries are plain data. Nothing here is trusted — every path a finder yields
//! is re-checked by `danger::vet` before it can be deleted.

use std::fmt;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Cat {
    Agents,
    Dev,
    Mobile,
    Browsers,
    Apps,
    Containers,
    System,
    Downloads,
    Projects,
    Manual,
}

pub const CATS: &[Cat] = &[
    Cat::Agents,
    Cat::Dev,
    Cat::Mobile,
    Cat::Browsers,
    Cat::Apps,
    Cat::Containers,
    Cat::System,
    Cat::Downloads,
    Cat::Projects,
    Cat::Manual,
];

impl Cat {
    pub fn title(self) -> &'static str {
        match self {
            Cat::Agents => "AI agents & copilots",
            Cat::Dev => "Build & package caches",
            Cat::Mobile => "Xcode, iOS & Android",
            Cat::Browsers => "Browsers",
            Cat::Apps => "Applications",
            Cat::Containers => "Docker & containers",
            Cat::System => "System junk",
            Cat::Downloads => "Downloads clutter",
            Cat::Projects => "Stale project artifacts",
            Cat::Manual => "Needs Terminal",
        }
    }
    pub fn glyph(self) -> &'static str {
        match self {
            Cat::Agents => "◆",
            Cat::Dev => "⬢",
            Cat::Mobile => "▲",
            Cat::Browsers => "◉",
            Cat::Apps => "▣",
            Cat::Containers => "▦",
            Cat::System => "⬟",
            Cat::Downloads => "▼",
            Cat::Projects => "◇",
            Cat::Manual => "⚙",
        }
    }
    pub fn blurb(self) -> &'static str {
        match self {
            Cat::Agents => {
                "Coding agents keep transcripts, indexes and model blobs forever. \
                 Credentials are never touched."
            }
            Cat::Dev => {
                "Compilers and package managers cache by design and almost never evict. \
                 This is usually the largest category on a developer's machine."
            }
            Cat::Mobile => {
                "Derived data, device symbols and simulator runtimes. Xcode rebuilds \
                 all of it on demand."
            }
            Cat::Browsers => "Page and GPU caches. Profiles, history and logins are untouched.",
            Cat::Apps => "Electron apps keep large render caches that regenerate silently.",
            Cat::Containers => {
                "Images, build cache and volumes live inside one sparse disk image, so \
                 deleting host files reclaims nothing. The prune entries talk to the \
                 daemon instead, and show what it reports as reclaimable."
            }
            Cat::System => "Logs, crash reports, saved window state, thumbnails, Trash.",
            Cat::Downloads => "Installers for apps you already installed, and aborted transfers.",
            Cat::Projects => {
                "Dependency and build folders in repositories you have not touched in a while."
            }
            Cat::Manual => {
                "Real space, but it needs a command this program will not run for you. \
                 Press c to copy the command."
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Risk {
    /// Pure cache. Deleting costs nothing but a cold start.
    Safe,
    /// Rebuilds or re-downloads. Costs time and bandwidth, never data.
    Rebuildable,
    /// Something you might actually want: history, transcripts, archives, models.
    Careful,
}

impl Risk {
    pub fn label(self) -> &'static str {
        match self {
            Risk::Safe => "safe",
            Risk::Rebuildable => "rebuild",
            Risk::Careful => "careful",
        }
    }
}

impl fmt::Display for Risk {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Act {
    /// Remove the directory itself.
    Dir,
    /// One row for the folder; removes its contents and keeps the folder.
    Clear,
    /// One row per direct child, for folders where granularity matters.
    Each,
    /// Remove exactly this path. Assigned at scan time to anything a typed
    /// finder discovered, where the found path *is* the thing to remove.
    Item,
    /// Report only; `hint` holds the command to run.
    Advise,
    /// Run a fixed command instead of removing a path. Used for container
    /// prunes, where the space is inside a VM and no host path can be deleted.
    /// The argv is always a compile-time constant and is never passed to a shell.
    Exec,
}

#[derive(Clone, Debug)]
pub enum Finder {
    /// One literal path (supports a leading `~`).
    At(&'static str),
    /// Entries of `base` whose name matches a `*` pattern.
    Glob {
        base: &'static str,
        pat: &'static str,
    },
    /// Directories named one of `names`, found under any of `roots`, untouched
    /// for at least `older_days`.
    Named {
        roots: &'static [&'static str],
        names: &'static [&'static str],
        depth: usize,
        older_days: u64,
    },
    /// Files under `base` with one of `exts`, at least `min_mb`, at least
    /// `older_days` old.
    Files {
        base: &'static str,
        exts: &'static [&'static str],
        depth: usize,
        min_mb: u64,
        older_days: u64,
    },
    /// Measure this path and report its size without ever offering to delete
    /// it. For things that are large and informative but must not be removed
    /// directly, like a container VM's disk image.
    Measured(&'static str),
    /// Ask the Docker daemon what it considers reclaimable, and expand into one
    /// runnable prune per category. Yields nothing when Docker is not installed
    /// or not running.
    DockerDf,
    /// Files anywhere under `roots` with an exact name (e.g. `.DS_Store`).
    Litter {
        roots: &'static [&'static str],
        names: &'static [&'static str],
        depth: usize,
    },
}

#[derive(Clone, Debug)]
pub struct Rule {
    pub cat: Cat,
    pub label: &'static str,
    pub detail: &'static str,
    pub risk: Risk,
    pub act: Act,
    pub find: Finder,
    /// Shown for `Act::Advise`, and as a footnote otherwise. `Act::Exec` items
    /// are produced by a probe, which supplies their argv directly.
    pub hint: &'static str,
}

fn r(
    cat: Cat,
    label: &'static str,
    risk: Risk,
    act: Act,
    find: Finder,
    detail: &'static str,
) -> Rule {
    Rule {
        cat,
        label,
        detail,
        risk,
        act,
        find,
        hint: "",
    }
}

fn advise(label: &'static str, hint: &'static str, detail: &'static str) -> Rule {
    Rule {
        cat: Cat::Manual,
        label,
        detail,
        risk: Risk::Rebuildable,
        act: Act::Advise,
        find: Finder::At(""),
        hint,
    }
}

/// A large thing worth knowing about that must not be deleted directly.
fn measured(
    cat: Cat,
    label: &'static str,
    path: &'static str,
    hint: &'static str,
    detail: &'static str,
) -> Rule {
    Rule {
        cat,
        label,
        detail,
        risk: Risk::Careful,
        act: Act::Advise,
        find: Finder::Measured(path),
        hint,
    }
}

/// Roots worth scanning for stale build output. Keep this list conservative —
/// a false positive here costs someone a rebuild.
const CODE_ROOTS: &[&str] = &[
    "~/projects",
    "~/work",
    "~/synheart",
    "~/study",
    "~/odin",
    "~/securo",
    "~/exploree-app",
    "~/terminal-app",
    "~/enochCodes-notes",
    "~/src",
    "~/code",
    "~/dev",
    "~/repos",
    "~/go/src",
];

const LITTER_ROOTS: &[&str] = &[
    "~/Downloads",
    "~/Documents",
    "~/Desktop",
    "~/projects",
    "~/work",
    "~/synheart",
];

pub fn catalog() -> Vec<Rule> {
    use Act::*;
    use Cat::*;
    use Finder::*;
    use Risk::*;

    // Grown in place by the platform sections below (macOS, Linux, Windows).
    // On any other target nothing extends it, and the compiler then flags the
    // mut as unused — silence it rather than reshaping the catalog.
    #[allow(unused_mut)]
    let mut rules = vec![
        // ───────────────────────────── AI agents & copilots ─────────────────
        r(
            Agents,
            "Claude Code · telemetry cache",
            Safe,
            Dir,
            At("~/.claude/statsig"),
            "Feature-flag and analytics cache. Regenerates on next launch.",
        ),
        r(
            Agents,
            "Claude Code · shell snapshots",
            Safe,
            Clear,
            At("~/.claude/shell-snapshots"),
            "Captured shell environments, one per session. Rewritten every run.",
        ),
        r(
            Agents,
            "Claude Code · todo state",
            Safe,
            Clear,
            At("~/.claude/todos"),
            "Per-session task lists from finished sessions.",
        ),
        r(
            Agents,
            "Claude Code · downloads",
            Safe,
            Clear,
            At("~/.claude/downloads"),
            "Files the agent fetched during past sessions.",
        ),
        r(
            Agents,
            "Claude Code · session transcripts",
            Careful,
            Each,
            At("~/.claude/projects"),
            "Full JSONL conversation history per project. Often the biggest item here — \
           and the one you lose /resume on.",
        ),
        r(
            Agents,
            "Claude Code · node cache",
            Safe,
            Dir,
            At("~/Library/Caches/claude-cli-nodejs"),
            "CLI runtime cache.",
        ),
        r(
            Agents,
            "Claude Code · node cache (XDG)",
            Safe,
            Dir,
            At("~/.cache/claude-cli-nodejs"),
            "CLI runtime cache in the XDG location.",
        ),
        r(
            Agents,
            "Claude Desktop · logs",
            Safe,
            Clear,
            At("~/Library/Logs/Claude"),
            "Desktop app logs.",
        ),
        r(
            Agents,
            "Claude Desktop · cache",
            Safe,
            Clear,
            At("~/Library/Caches/com.anthropic.claudefordesktop"),
            "Electron render and network cache.",
        ),
        r(
            Agents,
            "Codex · logs",
            Safe,
            Clear,
            At("~/.codex/log"),
            "OpenAI Codex CLI logs.",
        ),
        r(
            Agents,
            "Codex · sessions",
            Careful,
            Each,
            At("~/.codex/sessions"),
            "Recorded Codex sessions — your prompt history.",
        ),
        r(
            Agents,
            "Gemini CLI · temp",
            Safe,
            Clear,
            At("~/.gemini/tmp"),
            "Scratch files from Gemini CLI runs.",
        ),
        r(
            Agents,
            "Gemini CLI · cache",
            Safe,
            Dir,
            At("~/.gemini/cache"),
            "Response and model metadata cache.",
        ),
        r(
            Agents,
            "GitHub Copilot · cache",
            Safe,
            Dir,
            At("~/Library/Caches/copilot"),
            "Completion and index cache.",
        ),
        r(
            Agents,
            "GitHub Copilot · CLI state",
            Safe,
            Dir,
            At("~/.copilot/cache"),
            "Copilot CLI cache.",
        ),
        r(
            Agents,
            "Cline · cache",
            Safe,
            Dir,
            At("~/.cline/cache"),
            "Cline agent cache.",
        ),
        r(
            Agents,
            "Antigravity · caches",
            Safe,
            Dir,
            Glob {
                base: "~/.antigravity",
                pat: "*Cache*",
            },
            "Editor and extension caches.",
        ),
        r(
            Agents,
            "Antigravity · logs",
            Safe,
            Dir,
            At("~/.antigravity/logs"),
            "Agent logs.",
        ),
        r(
            Agents,
            "Cursor · render cache",
            Safe,
            Dir,
            Glob {
                base: "~/Library/Application Support/Cursor",
                pat: "*Cache*",
            },
            "Electron caches — Cache, CachedData, Code Cache, GPUCache.",
        ),
        r(
            Agents,
            "Cursor · logs",
            Safe,
            Dir,
            At("~/Library/Application Support/Cursor/logs"),
            "Editor logs.",
        ),
        r(
            Agents,
            "Cursor · workspace storage",
            Careful,
            Each,
            At("~/Library/Application Support/Cursor/User/workspaceStorage"),
            "Per-workspace state: open editors, undo stacks, chat threads.",
        ),
        r(
            Agents,
            "Cursor · local history",
            Careful,
            Each,
            At("~/Library/Application Support/Cursor/User/History"),
            "Cursor's own file-version history. Your only undo for some edits.",
        ),
        r(
            Agents,
            "Windsurf · render cache",
            Safe,
            Dir,
            Glob {
                base: "~/Library/Application Support/Windsurf",
                pat: "*Cache*",
            },
            "Electron caches.",
        ),
        r(
            Agents,
            "Continue · index",
            Rebuildable,
            Dir,
            At("~/.continue/index"),
            "Codebase embedding index. Rebuilds on next open.",
        ),
        r(
            Agents,
            "Continue · sessions",
            Careful,
            Each,
            At("~/.continue/sessions"),
            "Saved Continue chat sessions.",
        ),
        r(
            Agents,
            "Zed · cache",
            Safe,
            Dir,
            At("~/Library/Caches/dev.zed.Zed"),
            "Editor cache.",
        ),
        r(
            Agents,
            "ChatGPT desktop · cache",
            Safe,
            Clear,
            At("~/Library/Caches/com.openai.chat"),
            "Desktop app cache.",
        ),
        r(
            Agents,
            "Ollama · local models",
            Careful,
            Each,
            At("~/.ollama/models"),
            "Downloaded weights. Frequently tens of GB — and a slow re-pull.",
        ),
        r(
            Agents,
            "LM Studio · local models",
            Careful,
            Each,
            At("~/.lmstudio/models"),
            "Downloaded weights.",
        ),
        r(
            Agents,
            "Hugging Face · models",
            Rebuildable,
            Each,
            At("~/.cache/huggingface/hub"),
            "One row per downloaded model, so you can keep the ones you use. Each is \
             re-fetched on demand — slowly, if it is large.",
        ),
        r(
            Agents,
            "Hugging Face · datasets",
            Rebuildable,
            Each,
            At("~/.cache/huggingface/datasets"),
            "Cached datasets, one row each. Re-downloaded on the next load.",
        ),
        r(
            Agents,
            "Claude Code · debug logs",
            Safe,
            Dir,
            At("~/.claude/debug"),
            "Verbose per-session debug output.",
        ),
        r(
            Dev,
            "pre-commit · hook environments",
            Safe,
            Dir,
            At("~/.cache/pre-commit"),
            "Cloned hook repositories and their virtualenvs. Re-created on the next commit.",
        ),
        r(
            Agents,
            "PyTorch · hub cache",
            Rebuildable,
            Clear,
            At("~/.cache/torch"),
            "Pretrained checkpoints.",
        ),
        r(
            Agents,
            "Whisper · model cache",
            Rebuildable,
            Clear,
            At("~/.cache/whisper"),
            "Downloaded speech models.",
        ),
        // Conventional cache/log subfolders for less common agent CLIs. A rule
        // whose path does not exist yields nothing and never appears in the UI,
        // so covering them costs nothing.
        r(
            Agents,
            "cagent · cache",
            Safe,
            Clear,
            At("~/.cagent/cache"),
            "Agent runtime cache.",
        ),
        r(
            Agents,
            "macle · cache",
            Safe,
            Clear,
            At("~/.macle/cache"),
            "Agent runtime cache.",
        ),
        r(
            Agents,
            "zencode · cache",
            Safe,
            Clear,
            At("~/.zencode/cache"),
            "Agent runtime cache.",
        ),
        r(
            Agents,
            "agents · cache",
            Safe,
            Clear,
            At("~/.agents/cache"),
            "Shared agent cache directory.",
        ),
        r(
            Agents,
            "gateguard · logs",
            Safe,
            Clear,
            At("~/.gateguard/logs"),
            "Agent logs.",
        ),
        r(
            Agents,
            "WakaTime · logs",
            Safe,
            Clear,
            Files {
                base: "~/.wakatime",
                exts: &["log"],
                depth: 1,
                min_mb: 0,
                older_days: 0,
            },
            "Editor-time tracking logs. The CLI binary beside them is left alone.",
        ),
        // ───────────────────────────── Build & package caches ───────────────
        r(
            Dev,
            "Go · build cache",
            Safe,
            Clear,
            At("~/Library/Caches/go-build"),
            "Compiled package objects. Uncapped and never evicted — routinely the single \
           largest folder on a Go developer's machine.",
        ),
        r(
            Dev,
            "Go · module cache",
            Rebuildable,
            Dir,
            At("~/go/pkg/mod"),
            "Downloaded module sources. Files are read-only; removal fixes permissions first.",
        ),
        r(
            Dev,
            "Go · sum database",
            Safe,
            Dir,
            At("~/go/pkg/sumdb"),
            "Checksum database mirror.",
        ),
        r(
            Dev,
            "gopls · index",
            Safe,
            Clear,
            At("~/Library/Caches/gopls"),
            "Language-server index, one entry per module you have opened.",
        ),
        r(
            Dev,
            "goimports · cache",
            Safe,
            Clear,
            At("~/Library/Caches/goimports"),
            "Import resolution cache.",
        ),
        r(
            Dev,
            "golangci-lint · cache",
            Safe,
            Clear,
            At("~/Library/Caches/golangci-lint"),
            "Linter result cache.",
        ),
        r(
            Dev,
            "staticcheck · cache",
            Safe,
            Clear,
            At("~/Library/Caches/staticcheck"),
            "Analysis cache.",
        ),
        r(
            Dev,
            "Cargo · registry cache",
            Rebuildable,
            Dir,
            At("~/.cargo/registry/cache"),
            "Downloaded crate archives.",
        ),
        r(
            Dev,
            "Cargo · registry sources",
            Rebuildable,
            Dir,
            At("~/.cargo/registry/src"),
            "Unpacked crate sources.",
        ),
        r(
            Dev,
            "Cargo · registry index",
            Rebuildable,
            Dir,
            At("~/.cargo/registry/index"),
            "Crates.io index clone.",
        ),
        r(
            Dev,
            "Cargo · git checkouts",
            Rebuildable,
            Dir,
            At("~/.cargo/git/checkouts"),
            "Git dependency working copies.",
        ),
        r(
            Dev,
            "Cargo · git database",
            Rebuildable,
            Dir,
            At("~/.cargo/git/db"),
            "Bare clones of git dependencies.",
        ),
        r(
            Dev,
            "Gradle · caches",
            Rebuildable,
            Dir,
            At("~/.gradle/caches"),
            "Resolved dependencies and build output. Re-downloads on next build.",
        ),
        r(
            Dev,
            "Gradle · daemon logs",
            Safe,
            Clear,
            At("~/.gradle/daemon"),
            "Background daemon logs.",
        ),
        r(
            Dev,
            "Gradle · native",
            Safe,
            Dir,
            At("~/.gradle/native"),
            "Extracted native helpers.",
        ),
        r(
            Dev,
            "npm · package cache",
            Rebuildable,
            Dir,
            At("~/.npm/_cacache"),
            "Tarball and metadata cache.",
        ),
        r(
            Dev,
            "npm · npx cache",
            Rebuildable,
            Dir,
            At("~/.npm/_npx"),
            "Throwaway installs from npx invocations.",
        ),
        r(
            Dev,
            "npm · logs",
            Safe,
            Clear,
            At("~/.npm/_logs"),
            "Install failure logs.",
        ),
        r(
            Dev,
            "pnpm · content store",
            Rebuildable,
            Clear,
            At("~/Library/pnpm/store"),
            "Global content-addressed package store.",
        ),
        r(
            Dev,
            "Yarn · cache",
            Rebuildable,
            Clear,
            At("~/Library/Caches/Yarn"),
            "Package cache.",
        ),
        r(
            Dev,
            "Bun · install cache",
            Rebuildable,
            Clear,
            At("~/.bun/install/cache"),
            "Package cache.",
        ),
        r(
            Dev,
            "Deno · cache",
            Rebuildable,
            Clear,
            At("~/Library/Caches/deno"),
            "Remote module cache.",
        ),
        r(
            Dev,
            "Maven · repository",
            Rebuildable,
            Clear,
            At("~/.m2/repository"),
            "Downloaded artifacts.",
        ),
        r(
            Dev,
            "Dart/Flutter · package cache",
            Rebuildable,
            Clear,
            At("~/.pub-cache/hosted"),
            "Downloaded packages. Every project needs `flutter pub get` afterwards, \
           and you will need network to build.",
        ),
        r(
            Dev,
            "pip · wheel cache",
            Rebuildable,
            Clear,
            At("~/Library/Caches/pip"),
            "Downloaded and built wheels.",
        ),
        r(
            Dev,
            "pip · wheel cache (XDG)",
            Rebuildable,
            Clear,
            At("~/.cache/pip"),
            "Downloaded and built wheels.",
        ),
        r(
            Dev,
            "uv · cache",
            Rebuildable,
            Clear,
            At("~/.cache/uv"),
            "Python package cache.",
        ),
        r(
            Dev,
            "Composer · cache",
            Rebuildable,
            Clear,
            At("~/Library/Caches/composer"),
            "PHP package cache.",
        ),
        r(
            Dev,
            "Composer · cache (home)",
            Rebuildable,
            Clear,
            At("~/.composer/cache"),
            "PHP package cache.",
        ),
        r(
            Dev,
            "Puppeteer · browser builds",
            Rebuildable,
            Clear,
            At("~/.cache/puppeteer"),
            "Downloaded Chromium builds, one per version pinned by a project.",
        ),
        r(
            Dev,
            "Playwright · browser builds",
            Rebuildable,
            Clear,
            At("~/Library/Caches/ms-playwright"),
            "Downloaded browser binaries.",
        ),
        r(
            Dev,
            "Playwright for Go · browsers",
            Rebuildable,
            Clear,
            At("~/Library/Caches/ms-playwright-go"),
            "Downloaded browser binaries.",
        ),
        r(
            Dev,
            "Prisma · engines",
            Rebuildable,
            Clear,
            At("~/.cache/prisma"),
            "Query engine binaries.",
        ),
        r(
            Dev,
            "Zig · cache",
            Safe,
            Clear,
            At("~/.cache/zig"),
            "Compilation cache.",
        ),
        r(
            Dev,
            "SwiftPM · cache",
            Rebuildable,
            Clear,
            At("~/Library/Caches/org.swift.swiftpm"),
            "Package cache.",
        ),
        r(
            Dev,
            "SwiftPM · cache (home)",
            Rebuildable,
            Clear,
            At("~/.swiftpm/cache"),
            "Package cache.",
        ),
        r(
            Dev,
            "RubyGems · cache",
            Rebuildable,
            Clear,
            At("~/.gem/cache"),
            "Downloaded gems.",
        ),
        r(
            Dev,
            "Bundler · cache",
            Rebuildable,
            Clear,
            At("~/.bundle/cache"),
            "Downloaded gems.",
        ),
        r(
            Dev,
            "Hex · packages",
            Rebuildable,
            Clear,
            At("~/.hex/packages"),
            "Elixir package cache.",
        ),
        r(
            Dev,
            "Mix · build cache",
            Rebuildable,
            Clear,
            At("~/Library/Caches/mix"),
            "Elixir build cache.",
        ),
        r(
            Dev,
            "NuGet · packages",
            Rebuildable,
            Clear,
            At("~/.nuget/packages"),
            ".NET package cache.",
        ),
        r(
            Dev,
            "node-gyp · headers",
            Rebuildable,
            Clear,
            At("~/Library/Caches/node-gyp"),
            "Node headers for native builds.",
        ),
        r(
            Dev,
            "Electron · binaries",
            Rebuildable,
            Clear,
            At("~/Library/Caches/electron"),
            "Downloaded Electron runtimes.",
        ),
        r(
            Dev,
            "electron-builder · cache",
            Rebuildable,
            Clear,
            At("~/Library/Caches/electron-builder"),
            "Packaging toolchain cache.",
        ),
        r(
            Dev,
            "Next.js · SWC binaries",
            Safe,
            Clear,
            At("~/Library/Caches/next-swc"),
            "Compiler binaries, one per version.",
        ),
        r(
            Dev,
            "Turborepo · cache",
            Safe,
            Clear,
            At("~/Library/Caches/turbo"),
            "Task result cache.",
        ),
        r(
            Dev,
            "TypeScript · server cache",
            Safe,
            Clear,
            At("~/Library/Caches/typescript"),
            "Type acquisition cache.",
        ),
        r(
            Dev,
            "Eclipse JDT · workspaces",
            Safe,
            Dir,
            Glob {
                base: "~/Library/Caches",
                pat: "jdtls-*",
            },
            "Java language-server workspace per project. One folder per repo, \
           none of them shared.",
        ),
        r(
            Dev,
            "C/C++ IntelliSense · cache",
            Safe,
            Clear,
            At("~/Library/Caches/vscode-cpptools"),
            "Browse database for C/C++ projects.",
        ),
        r(
            Dev,
            "Bazel · cache",
            Rebuildable,
            Clear,
            At("~/Library/Caches/bazel"),
            "Build output base.",
        ),
        r(
            Dev,
            "SonarLint · storage",
            Safe,
            Clear,
            At("~/.sonarlint"),
            "Rule and analyzer storage.",
        ),
        r(
            Dev,
            "Sonar · cache",
            Safe,
            Clear,
            At("~/.sonar/cache"),
            "Analyzer downloads.",
        ),
        r(
            Dev,
            "Dart · analysis server",
            Safe,
            Clear,
            At("~/.dartServer"),
            "Analyzer state and logs.",
        ),
        r(
            Dev,
            "Flutter DevTools · cache",
            Safe,
            Clear,
            At("~/.flutter-devtools"),
            "DevTools assets.",
        ),
        r(
            Dev,
            "Biome · cache",
            Safe,
            Clear,
            At("~/.biome"),
            "Formatter and linter cache.",
        ),
        r(
            Dev,
            "Matplotlib · font cache",
            Safe,
            Clear,
            At("~/.matplotlib"),
            "Font index. Rebuilds on first plot.",
        ),
        // ───────────────────────────── Xcode, iOS & Android ─────────────────
        r(
            Mobile,
            "Xcode · derived data",
            Safe,
            Clear,
            At("~/Library/Developer/Xcode/DerivedData"),
            "Build intermediates and indexes. The first thing to delete, always.",
        ),
        r(
            Mobile,
            "Xcode · iOS device symbols",
            Rebuildable,
            Each,
            At("~/Library/Developer/Xcode/iOS DeviceSupport"),
            "Symbol sets per iOS version, ~3 GB each. Re-downloads when you next \
           attach that device.",
        ),
        r(
            Mobile,
            "Xcode · watchOS device symbols",
            Rebuildable,
            Each,
            At("~/Library/Developer/Xcode/watchOS DeviceSupport"),
            "Symbol sets per watchOS version.",
        ),
        r(
            Mobile,
            "Xcode · tvOS device symbols",
            Rebuildable,
            Each,
            At("~/Library/Developer/Xcode/tvOS DeviceSupport"),
            "Symbol sets per tvOS version.",
        ),
        r(
            Mobile,
            "Xcode · archives",
            Careful,
            Each,
            At("~/Library/Developer/Xcode/Archives"),
            "Shipped build archives. You need these to re-sign or symbolicate a \
           release you already submitted.",
        ),
        r(
            Mobile,
            "Xcode · device logs",
            Safe,
            Clear,
            At("~/Library/Developer/Xcode/iOS Device Logs"),
            "Crash logs pulled from attached devices.",
        ),
        r(
            Mobile,
            "Xcode · Interface Builder cache",
            Safe,
            Clear,
            At("~/Library/Developer/Xcode/UserData/IB Support"),
            "Storyboard render cache.",
        ),
        r(
            Mobile,
            "Xcode · coding assistant models",
            Rebuildable,
            Clear,
            At("~/Library/Developer/Xcode/CodingAssistant"),
            "On-device completion models. Re-downloaded by Xcode.",
        ),
        r(
            Mobile,
            "Xcode · application cache",
            Safe,
            Clear,
            At("~/Library/Caches/com.apple.dt.Xcode"),
            "General Xcode cache.",
        ),
        r(
            Mobile,
            "Simulator · caches",
            Safe,
            Clear,
            At("~/Library/Developer/CoreSimulator/Caches"),
            "Simulator support caches.",
        ),
        r(
            Mobile,
            "Simulator · devices",
            Careful,
            Each,
            At("~/Library/Developer/CoreSimulator/Devices"),
            "Every created simulator plus its installed apps and data. \
           Prefer `xcrun simctl delete unavailable` — see Needs Terminal.",
        ),
        r(
            Mobile,
            "XCTest · devices",
            Safe,
            Clear,
            At("~/Library/Developer/XCTestDevices"),
            "Test runner devices.",
        ),
        r(
            Mobile,
            "Android · emulator images",
            Careful,
            Each,
            At("~/Library/Android/sdk/system-images"),
            "Emulator system images, 2–8 GB each.",
        ),
        r(
            Mobile,
            "Android · virtual devices",
            Careful,
            Each,
            At("~/.android/avd"),
            "Created emulators and their disk images.",
        ),
        r(
            Mobile,
            "Android · cache",
            Safe,
            Clear,
            At("~/.android/cache"),
            "SDK manager cache.",
        ),
        r(
            Mobile,
            "Android Studio · caches",
            Safe,
            Dir,
            Glob {
                base: "~/Library/Caches/Google",
                pat: "AndroidStudio*",
            },
            "IDE index and build caches, one folder per installed version.",
        ),
        r(
            Mobile,
            "Android Studio · logs",
            Safe,
            Dir,
            Glob {
                base: "~/Library/Logs/Google",
                pat: "AndroidStudio*",
            },
            "IDE logs.",
        ),
        r(
            Mobile,
            "JetBrains · caches",
            Safe,
            Clear,
            At("~/Library/Caches/JetBrains"),
            "Index and local history for IntelliJ-family IDEs.",
        ),
        // ───────────────────────────── Browsers ─────────────────────────────
        r(
            Browsers,
            "Brave · cache",
            Safe,
            Clear,
            At("~/Library/Caches/BraveSoftware"),
            "Page, code and GPU cache. Logins and history live elsewhere.",
        ),
        r(
            Browsers,
            "Brave · app cache",
            Safe,
            Clear,
            At("~/Library/Caches/com.brave.Browser"),
            "Application-level cache.",
        ),
        r(
            Browsers,
            "Chrome · cache",
            Safe,
            Clear,
            At("~/Library/Caches/Google/Chrome"),
            "Page and GPU cache.",
        ),
        r(
            Browsers,
            "Chrome · app cache",
            Safe,
            Clear,
            At("~/Library/Caches/com.google.Chrome"),
            "Application-level cache.",
        ),
        r(
            Browsers,
            "Safari · cache",
            Safe,
            Clear,
            At("~/Library/Caches/com.apple.Safari"),
            "Page cache.",
        ),
        r(
            Browsers,
            "Firefox · cache",
            Safe,
            Clear,
            At("~/Library/Caches/Firefox"),
            "Page cache across profiles.",
        ),
        r(
            Browsers,
            "Arc · cache",
            Safe,
            Clear,
            At("~/Library/Caches/company.thebrowser.Browser"),
            "Page and GPU cache.",
        ),
        r(
            Browsers,
            "Edge · cache",
            Safe,
            Clear,
            At("~/Library/Caches/com.microsoft.edgemac"),
            "Page and GPU cache.",
        ),
        // ───────────────────────────── Applications ─────────────────────────
        r(
            Apps,
            "VS Code · render cache",
            Safe,
            Dir,
            Glob {
                base: "~/Library/Application Support/Code",
                pat: "*Cache*",
            },
            "Cache, CachedData, Code Cache, GPUCache, CachedExtensionVSIXs.",
        ),
        r(
            Apps,
            "VS Code · logs",
            Safe,
            Clear,
            At("~/Library/Application Support/Code/logs"),
            "Window and extension host logs.",
        ),
        r(
            Apps,
            "VS Code · workspace storage",
            Careful,
            Each,
            At("~/Library/Application Support/Code/User/workspaceStorage"),
            "Per-workspace state. Clearing resets open editors and extension state.",
        ),
        r(
            Apps,
            "VS Code · local history",
            Careful,
            Each,
            At("~/Library/Application Support/Code/User/History"),
            "Editor's own file-version history.",
        ),
        r(
            Apps,
            "Slack · caches",
            Safe,
            Dir,
            Glob {
                base: "~/Library/Application Support/Slack",
                pat: "*Cache*",
            },
            "Render and service-worker caches.",
        ),
        r(
            Apps,
            "Slack · service worker",
            Safe,
            Clear,
            At("~/Library/Application Support/Slack/Service Worker/CacheStorage"),
            "Cached assets for the web client.",
        ),
        r(
            Apps,
            "Discord · caches",
            Safe,
            Dir,
            Glob {
                base: "~/Library/Application Support/discord",
                pat: "*Cache*",
            },
            "Render caches.",
        ),
        r(
            Apps,
            "Spotify · offline cache",
            Rebuildable,
            Clear,
            At("~/Library/Caches/com.spotify.client"),
            "Cached audio. Re-streams on demand.",
        ),
        r(
            Apps,
            "Raycast · cache",
            Safe,
            Clear,
            At("~/Library/Caches/com.raycast.macos"),
            "Index and extension cache.",
        ),
        r(
            Apps,
            "Postman · cache",
            Safe,
            Clear,
            At("~/Library/Application Support/Postman/Cache"),
            "Response and asset cache.",
        ),
        r(
            Apps,
            "Figma · cache",
            Safe,
            Clear,
            At("~/Library/Caches/com.figma.Desktop"),
            "Document and font cache.",
        ),
        r(
            Apps,
            "Notion · cache",
            Safe,
            Dir,
            Glob {
                base: "~/Library/Application Support/Notion",
                pat: "*Cache*",
            },
            "Render caches.",
        ),
        // ───────────────────────────── Docker & containers ──────────────────
        // Host-side files that really are deletable. Everything that matters
        // for size lives inside the VM disk image and is handled by the prune
        // entries below, which talk to the daemon.
        r(
            Containers,
            "Docker Desktop · logs",
            Safe,
            Clear,
            At("~/Library/Containers/com.docker.docker/Data/log"),
            "Daemon and VM logs on the host side.",
        ),
        r(
            Containers,
            "Docker Desktop · app cache",
            Safe,
            Clear,
            At("~/Library/Caches/com.docker.docker"),
            "Electron and update cache for the desktop app.",
        ),
        r(
            Containers,
            "Docker Desktop · CLI logs",
            Safe,
            Clear,
            At("~/.docker/desktop/log"),
            "Logs written by the desktop helper.",
        ),
        r(
            Containers,
            "Docker Scout · cache",
            Safe,
            Clear,
            At("~/.docker/scout"),
            "Vulnerability database and analysis cache. Re-fetched on demand.",
        ),
        r(
            Containers,
            "OrbStack · logs",
            Safe,
            Clear,
            At("~/.orbstack/log"),
            "OrbStack daemon logs.",
        ),
        r(
            Containers,
            "minikube · cached ISOs and images",
            Rebuildable,
            Clear,
            At("~/.minikube/cache"),
            "Downloaded Kubernetes ISOs and preloaded image tarballs. Several GB \
             per version, re-downloaded when a cluster is created.",
        ),
        r(
            Containers,
            "minikube · cluster disks",
            Careful,
            Each,
            At("~/.minikube/machines"),
            "Each cluster's virtual disk, with whatever you deployed into it.",
        ),
        r(
            Containers,
            "Vagrant · boxes",
            Rebuildable,
            Each,
            At("~/.vagrant.d/boxes"),
            "Downloaded base boxes, one per version. Large and re-downloadable.",
        ),
        r(
            Containers,
            "Colima · instances",
            Careful,
            Each,
            At("~/.colima"),
            "Colima VM state and disks. Removing an instance loses its containers.",
        ),
        r(
            Containers,
            "Lima · instances",
            Careful,
            Each,
            At("~/.lima"),
            "Lima VM instances and their disk images.",
        ),
        r(
            Containers,
            "Podman · machine images",
            Careful,
            Each,
            At("~/.local/share/containers/podman/machine"),
            "Podman machine disk images. Removing one loses its containers.",
        ),
        r(
            Containers,
            "Rancher Desktop · VM",
            Careful,
            Clear,
            At("~/Library/Application Support/rancher-desktop/lima"),
            "Rancher Desktop's Lima VM and its disk image.",
        ),
        // Sizes worth knowing, that must not be deleted from the host side.
        measured(
            Containers,
            "Docker Desktop · VM disk image",
            "~/Library/Containers/com.docker.docker/Data",
            "docker system df   # then prune below; Docker Desktop > Troubleshoot > Clean / Purge data",
            "Every image, container and volume lives in one sparse file here. Deleting \
             it by hand destroys all of them at once, so it is reported, never removed. \
             Pruning is what frees space inside it.",
        ),
        measured(
            Containers,
            "OrbStack · data image",
            "~/Library/Group Containers/HUAQ24HBR6.dev.orbstack/data",
            "docker system df   # prune below; OrbStack shrinks the image on its own",
            "OrbStack's sparse data image. It grows and shrinks automatically as you \
             add and delete data, so pruning inside it is all that is needed.",
        ),
        // Asks the daemon what it can actually free, then offers to free it.
        // Expands into one entry per type and yields nothing if Docker is absent.
        Rule {
            cat: Containers,
            label: "Docker · reclaimable",
            detail: "",
            risk: Risk::Safe,
            act: Act::Exec,
            find: DockerDf,
            hint: "",
        },
        // ───────────────────────────── System junk ──────────────────────────
        r(
            System,
            "Trash",
            Rebuildable,
            Clear,
            At("~/.Trash"),
            "Already-deleted files, still occupying space.",
        ),
        r(
            System,
            "User logs",
            Safe,
            Clear,
            At("~/Library/Logs"),
            "Application logs.",
        ),
        r(
            System,
            "Crash reports",
            Safe,
            Clear,
            At("~/Library/Application Support/CrashReporter"),
            "Crash and hang reports.",
        ),
        r(
            System,
            "Saved application state",
            Safe,
            Clear,
            At("~/Library/Saved Application State"),
            "Restored window positions per app. Regenerates; apps reopen blank once.",
        ),
        r(
            System,
            "QuickLook thumbnails",
            Safe,
            Clear,
            At("~/Library/Caches/com.apple.QuickLook.thumbnailcache"),
            "Finder preview thumbnails.",
        ),
        r(
            System,
            "Help viewer cache",
            Safe,
            Clear,
            At("~/Library/Caches/com.apple.helpd"),
            "Downloaded help content.",
        ),
        r(
            System,
            "Mail downloads",
            Rebuildable,
            Clear,
            At("~/Library/Containers/com.apple.mail/Data/Library/Mail Downloads"),
            "Attachments opened from Mail. Still on the server.",
        ),
        r(
            System,
            ".DS_Store litter",
            Safe,
            Clear,
            Litter {
                roots: LITTER_ROOTS,
                names: &[".DS_Store"],
                depth: 8,
            },
            "Finder metadata files scattered through your folders.",
        ),
        // ───────────────────────────── Downloads clutter ────────────────────
        r(
            Downloads,
            "App installers",
            Rebuildable,
            Clear,
            Files {
                base: "~/Downloads",
                exts: &["dmg", "pkg"],
                depth: 2,
                min_mb: 20,
                older_days: 7,
            },
            "Disk images and installer packages over 20 MB, older than a week. \
           The apps are installed; these are the wrappers.",
        ),
        r(
            Downloads,
            "Disk images & archives",
            Rebuildable,
            Clear,
            Files {
                base: "~/Downloads",
                exts: &["iso", "img"],
                depth: 2,
                min_mb: 100,
                older_days: 30,
            },
            "Large images older than a month.",
        ),
        r(
            Downloads,
            "Aborted downloads",
            Safe,
            Clear,
            Files {
                base: "~/Downloads",
                exts: &["crdownload", "download", "part", "partial"],
                depth: 2,
                min_mb: 1,
                older_days: 1,
            },
            "Incomplete transfers. Fragments, not files.",
        ),
        // ───────────────────────────── Stale project artifacts ──────────────
        r(
            Projects,
            "node_modules (90+ days idle)",
            Rebuildable,
            Clear,
            Named {
                roots: CODE_ROOTS,
                names: &["node_modules"],
                depth: 4,
                older_days: 90,
            },
            "Dependency trees in repositories untouched for three months. \
           `npm install` restores them.",
        ),
        r(
            Projects,
            "Rust target dirs (90+ days idle)",
            Rebuildable,
            Clear,
            Named {
                roots: CODE_ROOTS,
                names: &["target"],
                depth: 4,
                older_days: 90,
            },
            "Rust build output. Often the largest folder in a repo.",
        ),
        r(
            Projects,
            "Build output (90+ days idle)",
            Rebuildable,
            Clear,
            Named {
                roots: CODE_ROOTS,
                names: &[
                    ".next",
                    "dist",
                    "build",
                    ".turbo",
                    ".parcel-cache",
                    ".dart_tool",
                ],
                depth: 4,
                older_days: 90,
            },
            "Framework build directories in idle repositories.",
        ),
        r(
            Projects,
            "CocoaPods (90+ days idle)",
            Rebuildable,
            Clear,
            Named {
                roots: CODE_ROOTS,
                names: &["Pods"],
                depth: 4,
                older_days: 90,
            },
            "Installed pods. `pod install` restores them.",
        ),
        r(
            Projects,
            "Python caches",
            Safe,
            Clear,
            Named {
                roots: CODE_ROOTS,
                names: &["__pycache__", ".pytest_cache", ".mypy_cache", ".ruff_cache"],
                depth: 5,
                older_days: 0,
            },
            "Bytecode and tool caches. Always regenerated.",
        ),
        // ───────────────────────────── Needs Terminal ───────────────────────
        advise(
            "Docker / OrbStack disk image",
            "docker system prune -a",
            "Covered in detail by the Docker & containers category, which asks the \
             daemon what is reclaimable. This is the blunt equivalent. Add --volumes \
             only if you are certain no volume holds data you want.",
        ),
        advise(
            "Go caches, the supported way",
            "go clean -cache -modcache -fuzzcache",
            "Equivalent to the Go entries above, run through the toolchain so it \
             rebuilds its bookkeeping correctly.",
        ),
    ];

    // The catalog is one list; entries for another OS simply find nothing and
    // are skipped by `scan::resolve`. Advisories are the exception — they have
    // no path to fail on — so the platform-specific ones are compiled in only
    // where they make sense.
    #[cfg(target_os = "macos")]
    rules.extend(macos_advisories());
    #[cfg(target_os = "linux")]
    rules.extend(linux_rules());
    #[cfg(target_os = "windows")]
    rules.extend(windows_rules());

    rules
}

/// Needs-Terminal entries that only make sense on macOS.
#[cfg(target_os = "macos")]
fn macos_advisories() -> Vec<Rule> {
    vec![
        advise(
            "Time Machine local snapshots",
            "sudo tmutil thinlocalsnapshots / 999999999999 4",
            "macOS keeps hourly local backups on the internal SSD. They are the single \
             largest hidden consumer on most Macs and appear only as 'System Data'. \
             Check first with: tmutil listlocalsnapshots /",
        ),
        advise(
            "Unavailable iOS simulators",
            "xcrun simctl delete unavailable",
            "Removes simulators whose runtime is no longer installed. Safe, and \
             usually worth several GB.",
        ),
        advise(
            "Unused simulator runtimes",
            "xcrun simctl runtime list && xcrun simctl runtime delete <id>",
            "Each installed iOS runtime is 5–12 GB. Keep the versions you actually test on.",
        ),
        advise(
            "Homebrew cache",
            "brew cleanup -s --prune=all && rm -rf \"$(brew --cache)\"",
            "Old formula versions and every downloaded bottle.",
        ),
        advise(
            "Unified system log store",
            "sudo log erase --all",
            "The system-wide log database. Frequently 2–5 GB.",
        ),
        advise(
            "Old iOS device backups",
            "open ~/Library/Application\\ Support/MobileSync/Backup",
            "Each archived iPhone backup is 10–60 GB. Review before deleting — \
             these are not regenerated.",
        ),
    ]
}

/// Linux equivalents of the macOS entries above. Most tools follow the XDG
/// layout, so caches live under `~/.cache` and profiles under `~/.config`.
/// Paths this machine does not have are skipped by `scan::resolve`.
#[cfg(target_os = "linux")]
fn linux_rules() -> Vec<Rule> {
    use Act::*;
    use Cat::*;
    use Finder::*;
    use Risk::*;

    // Pick the package manager the host actually has, so the command we offer
    // is never a command for some other distribution. Nothing recognized here
    // (NixOS, Gentoo, something exotic) means no advisory at all: a wrong
    // guess is worse than silence.
    let pkg: Option<(&str, &str)> = if std::path::Path::new("/etc/apt").is_dir() {
        Some((
            "sudo apt-get clean",
            "Downloaded .deb packages in /var/cache/apt. Re-downloadable, never \
             needed for an installed program.",
        ))
    } else if std::path::Path::new("/etc/dnf").is_dir() {
        Some((
            "sudo dnf clean all",
            "Downloaded RPM packages and cached metadata. Re-downloadable, never \
             needed for an installed program.",
        ))
    } else if std::path::Path::new("/etc/pacman.conf").is_file() {
        Some((
            "sudo pacman -Sc",
            "Cached packages in /var/cache/pacman/pkg. Keep them if you may need \
             to downgrade; they are re-downloadable otherwise.",
        ))
    } else if std::path::Path::new("/etc/zypp").is_dir() {
        Some((
            "sudo zypper clean",
            "Cached RPM packages and repository metadata in /var/cache/zypp. \
             Re-downloadable.",
        ))
    } else if std::path::Path::new("/etc/apk").is_dir() {
        Some((
            "sudo apk cache clean",
            "Cached .apk packages, kept only when the local cache is enabled \
             (diskless/LBU setups).",
        ))
    } else {
        None
    };

    let mut out = vec![
        // ───────────────────────────── AI agents & copilots ─────────────────
        r(
            Agents,
            "OpenCode · cache",
            Safe,
            Dir,
            At("~/.cache/opencode"),
            "Language-server and session cache. Regenerates on next launch.",
        ),
        r(
            Agents,
            "OpenCode Desktop · updater downloads",
            Safe,
            Dir,
            At("~/.cache/@opencodedesktop-updater"),
            "Installers and delta updates kept after an update.",
        ),
        r(
            Agents,
            "OpenCode Desktop · render caches",
            Safe,
            Dir,
            Glob {
                base: "~/.config/ai.opencode.desktop",
                pat: "*Cache*",
            },
            "Cache, Code Cache and GPU caches.",
        ),
        // ───────────────────────────── Build & package caches ───────────────
        r(
            Dev,
            "Go build cache",
            Safe,
            Dir,
            At("~/.cache/go-build"),
            "Compiled package objects. Uncapped and never evicted.",
        ),
        r(
            Dev,
            "Go · gopls cache",
            Safe,
            Dir,
            At("~/.cache/gopls"),
            "Language-server indexes and parse caches.",
        ),
        r(
            Dev,
            "Go · goimports cache",
            Safe,
            Dir,
            At("~/.cache/goimports"),
            "Import-resolution cache.",
        ),
        r(
            Dev,
            "Go · golangci-lint cache",
            Safe,
            Dir,
            At("~/.cache/golangci-lint"),
            "Linter result cache.",
        ),
        r(
            Dev,
            "Go · staticcheck cache",
            Safe,
            Dir,
            At("~/.cache/staticcheck"),
            "Static analysis cache.",
        ),
        r(
            Dev,
            "node-gyp headers",
            Safe,
            Dir,
            At("~/.cache/node-gyp"),
            "Downloaded Node headers used to compile native modules.",
        ),
        r(
            Dev,
            "Electron downloads",
            Safe,
            Dir,
            At("~/.cache/electron"),
            "Electron binaries fetched by package installs.",
        ),
        r(
            Dev,
            "electron-builder cache",
            Safe,
            Dir,
            At("~/.cache/electron-builder"),
            "Packaging tools and prebuilt app images.",
        ),
        r(
            Dev,
            "Turborepo cache",
            Safe,
            Dir,
            At("~/.cache/turbo"),
            "Task outputs from previous monorepo runs.",
        ),
        r(
            Dev,
            "TypeScript cache",
            Safe,
            Dir,
            At("~/.cache/typescript"),
            "Compiler and language-service cache.",
        ),
        r(
            Dev,
            "Bazel cache",
            Safe,
            Dir,
            At("~/.cache/bazel"),
            "Action cache and fetched external repositories.",
        ),
        r(
            Dev,
            "Yarn cache",
            Safe,
            Dir,
            // Lowercase: Linux caches live under the XDG name, and Linux
            // filesystems are case-sensitive. The macOS entry above keeps the
            // `~/Library/Caches/Yarn` casing that Yarn uses there.
            At("~/.cache/yarn"),
            "Downloaded package tarballs.",
        ),
        r(
            Dev,
            "Deno cache",
            Safe,
            Dir,
            At("~/.cache/deno"),
            "Remote modules and compiled output.",
        ),
        r(
            Dev,
            "Composer cache",
            Safe,
            Dir,
            At("~/.cache/composer"),
            "Downloaded PHP packages.",
        ),
        r(
            Dev,
            "JetBrains · caches",
            Safe,
            Dir,
            At("~/.cache/JetBrains"),
            "Index and local history for IntelliJ-family IDEs.",
        ),
        r(
            Dev,
            "VS Code C++ tools cache",
            Safe,
            Dir,
            At("~/.cache/vscode-cpptools"),
            "IntelliSense databases and downloaded toolchains.",
        ),
        // ───────────────────────────── Browsers ─────────────────────────────
        r(
            Browsers,
            "Brave · cache",
            Safe,
            Clear,
            At("~/.cache/BraveSoftware"),
            "Page, code and GPU cache. Logins and history live elsewhere.",
        ),
        r(
            Browsers,
            "Firefox · cache",
            Safe,
            Clear,
            At("~/.cache/mozilla"),
            "Page cache across profiles.",
        ),
        r(
            Browsers,
            "Chrome · cache",
            Safe,
            Clear,
            At("~/.cache/google-chrome"),
            "Page and GPU cache.",
        ),
        r(
            Browsers,
            "Chromium · cache",
            Safe,
            Clear,
            At("~/.cache/chromium"),
            "Page and GPU cache.",
        ),
        r(
            Browsers,
            "Edge · cache",
            Safe,
            Clear,
            At("~/.cache/microsoft-edge"),
            "Page and GPU cache.",
        ),
        // ───────────────────────────── Applications ─────────────────────────
        r(
            Apps,
            "VS Code · render caches",
            Safe,
            Dir,
            Glob {
                base: "~/.config/Code",
                pat: "*Cache*",
            },
            "Cache, CachedData, Code Cache, GPUCache and CachedExtensionVSIXs.",
        ),
        r(
            Apps,
            "VS Code · logs",
            Safe,
            Clear,
            At("~/.config/Code/logs"),
            "Window and extension host logs.",
        ),
        r(
            Apps,
            "VS Code · workspace storage",
            Careful,
            Each,
            At("~/.config/Code/User/workspaceStorage"),
            "Per-workspace state. Clearing resets open editors and extension state.",
        ),
        r(
            Apps,
            "VS Code · local history",
            Careful,
            Each,
            At("~/.config/Code/User/History"),
            "Editor's own file-version history.",
        ),
        r(
            Apps,
            "Cursor · render caches",
            Safe,
            Dir,
            Glob {
                base: "~/.config/Cursor",
                pat: "*Cache*",
            },
            "Cache, Code Cache and GPU caches.",
        ),
        r(
            Apps,
            "Cursor · logs",
            Safe,
            Clear,
            At("~/.config/Cursor/logs"),
            "Window and extension host logs.",
        ),
        r(
            Apps,
            "Cursor · workspace storage",
            Careful,
            Each,
            At("~/.config/Cursor/User/workspaceStorage"),
            "Per-workspace state. Clearing resets open editors and extension state.",
        ),
        r(
            Apps,
            "Cursor · local history",
            Careful,
            Each,
            At("~/.config/Cursor/User/History"),
            "Editor's own file-version history.",
        ),
        r(
            Apps,
            "Slack · caches",
            Safe,
            Dir,
            Glob {
                base: "~/.config/Slack",
                pat: "*Cache*",
            },
            "Render and service-worker caches.",
        ),
        r(
            Apps,
            "Discord · caches",
            Safe,
            Dir,
            Glob {
                base: "~/.config/discord",
                pat: "*Cache*",
            },
            "Render caches.",
        ),
        r(
            Apps,
            "Zed · cache",
            Safe,
            Dir,
            At("~/.cache/zed"),
            "Language-server and project caches.",
        ),
        // ───────────────────────────── System junk ──────────────────────────
        r(
            System,
            "Trash",
            Rebuildable,
            Clear,
            At("~/.local/share/Trash/files"),
            "Already-deleted files, still occupying space. Select it together with \
             the .trashinfo records below, or file managers show entries that can \
             no longer be restored.",
        ),
        // Each deleted file has a matching .trashinfo here. Two Clear rows, not
        // one over the parent: Clear removes every child, and that would delete
        // the files/ and info/ folders themselves, which the spec expects to exist.
        r(
            System,
            "Trash · restore records",
            Rebuildable,
            Clear,
            At("~/.local/share/Trash/info"),
            "The .trashinfo entry for each trashed file. Clear alongside Trash.",
        ),
        r(
            System,
            "Thumbnails",
            Safe,
            Clear,
            At("~/.cache/thumbnails"),
            "File-manager preview thumbnails.",
        ),
        r(
            System,
            "Font cache",
            Safe,
            Clear,
            At("~/.cache/fontconfig"),
            "Generated font index. Rebuilt on next use.",
        ),
        r(
            System,
            "Mesa shader cache",
            Safe,
            Clear,
            At("~/.cache/mesa_shader_cache"),
            "Compiled GPU shaders. Regenerate on next launch.",
        ),
        // ───────────────────────────── Downloads clutter ────────────────────
        r(
            Downloads,
            "Linux installers",
            Rebuildable,
            Clear,
            Files {
                base: "~/Downloads",
                exts: &["deb", "rpm", "appimage", "snap"],
                depth: 2,
                min_mb: 20,
                older_days: 7,
            },
            "Distribution packages and AppImages over 20 MB, older than a week. \
             The apps are installed; these are the wrappers.",
        ),
        // ───────────────────────────── Xcode, iOS & Android ─────────────────
        r(
            Mobile,
            "Android Studio · caches",
            Safe,
            Dir,
            Glob {
                base: "~/.cache/Google",
                pat: "AndroidStudio*",
            },
            "IDE index and build caches, one folder per installed version.",
        ),
        r(
            Mobile,
            "Android · emulator images",
            Careful,
            Each,
            At("~/Android/Sdk/system-images"),
            "Emulator system images, 2–8 GB each.",
        ),
        // ───────────────────────────── Docker & containers ──────────────────
        measured(
            Containers,
            "Podman · rootless storage",
            "~/.local/share/containers/storage",
            "podman system prune -a",
            "Images, containers and volumes for rootless Podman. Pruning inside \
             it is what frees space; deleting the directory loses every container.",
        ),
        // ───────────────────────────── Needs Terminal ───────────────────────
        advise(
            "systemd journal",
            "sudo journalctl --vacuum-size=200M",
            "The persistent journal is capped only if you cap it. Check the size \
             first with: journalctl --disk-usage",
        ),
    ];

    // Only offered when a package manager whose command we know is actually
    // present — never a guess for a distribution this is not.
    if let Some((pkg_hint, pkg_detail)) = pkg {
        out.push(advise("Distribution package cache", pkg_hint, pkg_detail));
    }

    out.push(advise(
        "Unused Flatpak runtimes",
        "flatpak uninstall --unused",
        "Runtimes left behind after apps were removed or updated.",
    ));
    // Not a `sudo rm` glob into a root-owned directory: tmpfiles applies the
    // age policy systemd itself ships (see the 2w entry for this directory in
    // /usr/lib/tmpfiles.d/systemd.conf), and coredumpctl shows what is there
    // before anything goes.
    out.push(advise(
        "Systemd core dumps",
        "sudo systemd-tmpfiles --clean",
        "Crash dumps from crashed processes. Review them first with: \
         sudo coredumpctl --no-pager list. This cleans on systemd's own age \
         policy (two weeks) rather than deleting everything in one glob.",
    ));

    out
}

/// Windows catalog. Per-user caches live under `AppData\Local`; roaming app
/// state (Electron apps, VS Code) under `AppData\Roaming`. Rules are written
/// with `/` and rewritten by `expand`. Paths this machine does not have are
/// skipped by `scan::resolve`, and everything still passes through
/// `danger::vet`, which refuses anything outside the user profile.
#[cfg(target_os = "windows")]
fn windows_rules() -> Vec<Rule> {
    use Act::*;
    use Cat::*;
    use Finder::*;
    use Risk::*;

    vec![
        // ───────────────────────────── AI agents & copilots ─────────────────
        r(
            Agents,
            "Cursor · render cache",
            Safe,
            Dir,
            Glob {
                base: "~/AppData/Roaming/Cursor",
                pat: "*Cache*",
            },
            "Electron caches — Cache, CachedData, Code Cache, GPUCache.",
        ),
        r(
            Agents,
            "Cursor · logs",
            Safe,
            Dir,
            At("~/AppData/Roaming/Cursor/logs"),
            "Editor logs.",
        ),
        r(
            Agents,
            "Cursor · workspace storage",
            Careful,
            Each,
            At("~/AppData/Roaming/Cursor/User/workspaceStorage"),
            "Per-workspace state: open editors, undo stacks, chat threads.",
        ),
        r(
            Agents,
            "Cursor · local history",
            Careful,
            Each,
            At("~/AppData/Roaming/Cursor/User/History"),
            "Cursor's own file-version history. Your only undo for some edits.",
        ),
        r(
            Agents,
            "Windsurf · render cache",
            Safe,
            Dir,
            Glob {
                base: "~/AppData/Roaming/Windsurf",
                pat: "*Cache*",
            },
            "Electron caches.",
        ),
        // ───────────────────────────── Build & package caches ───────────────
        r(
            Dev,
            "Go build cache",
            Safe,
            Dir,
            At("~/AppData/Local/go-build"),
            "Compiled package objects. Uncapped and never evicted.",
        ),
        r(
            Dev,
            "Go · gopls cache",
            Safe,
            Dir,
            At("~/AppData/Local/gopls"),
            "Language-server indexes and parse caches.",
        ),
        r(
            Dev,
            "Go · golangci-lint cache",
            Safe,
            Dir,
            At("~/AppData/Local/golangci-lint"),
            "Linter result cache.",
        ),
        r(
            Dev,
            "Go · staticcheck cache",
            Safe,
            Dir,
            At("~/AppData/Local/staticcheck"),
            "Static analysis cache.",
        ),
        r(
            Dev,
            "npm · package cache (Windows)",
            Safe,
            Dir,
            At("~/AppData/Local/npm-cache"),
            "Downloaded tarballs. `npm install` refetches what it needs.",
        ),
        r(
            Dev,
            "Yarn · cache (Windows)",
            Safe,
            Dir,
            At("~/AppData/Local/Yarn/Cache"),
            "Downloaded package tarballs.",
        ),
        r(
            Dev,
            "pnpm · content store (Windows)",
            Rebuildable,
            Dir,
            At("~/AppData/Local/pnpm/store"),
            "Hard-linked package store shared by every project. Re-downloads on the \
             next install.",
        ),
        r(
            Dev,
            "pnpm · metadata cache (Windows)",
            Safe,
            Dir,
            At("~/AppData/Local/pnpm-cache"),
            "Registry metadata.",
        ),
        r(
            Dev,
            "pip · cache (Windows)",
            Safe,
            Dir,
            At("~/AppData/Local/pip/Cache"),
            "Downloaded wheels and HTTP cache.",
        ),
        r(
            Dev,
            "uv · cache (Windows)",
            Safe,
            Dir,
            At("~/AppData/Local/uv/cache"),
            "Downloaded and built Python packages.",
        ),
        r(
            Dev,
            "NuGet · HTTP and plugin caches",
            Safe,
            Dir,
            Glob {
                base: "~/AppData/Local/NuGet",
                pat: "*-cache",
            },
            "v3-cache and plugins-cache. Restored on the next `dotnet restore`.",
        ),
        r(
            Dev,
            "node-gyp headers (Windows)",
            Safe,
            Dir,
            At("~/AppData/Local/node-gyp"),
            "Downloaded Node headers used to compile native modules.",
        ),
        r(
            Dev,
            "Electron downloads (Windows)",
            Safe,
            Dir,
            At("~/AppData/Local/electron/Cache"),
            "Electron binaries fetched by package installs.",
        ),
        r(
            Dev,
            "electron-builder cache (Windows)",
            Safe,
            Dir,
            At("~/AppData/Local/electron-builder/Cache"),
            "Packaging tools and prebuilt app images.",
        ),
        r(
            Dev,
            "Deno cache (Windows)",
            Safe,
            Dir,
            At("~/AppData/Local/deno"),
            "Remote modules and compiled output.",
        ),
        r(
            Dev,
            "Composer cache (Windows)",
            Safe,
            Dir,
            At("~/AppData/Local/Composer"),
            "Downloaded PHP packages.",
        ),
        r(
            Dev,
            "TypeScript cache (Windows)",
            Safe,
            Dir,
            At("~/AppData/Local/Microsoft/TypeScript"),
            "Language-service type acquisition cache.",
        ),
        r(
            Dev,
            "VS Code C++ tools cache",
            Safe,
            Dir,
            At("~/AppData/Local/Microsoft/vscode-cpptools"),
            "IntelliSense databases.",
        ),
        r(
            Dev,
            "JetBrains · IDE caches",
            Rebuildable,
            Dir,
            Glob {
                base: "~/AppData/Local/JetBrains",
                pat: "*20*",
            },
            "Index, logs and local history per IDE version. Toolbox and its installed \
             IDEs sit beside these and are not matched.",
        ),
        // ───────────────────────────── Xcode, iOS & Android ─────────────────
        r(
            Mobile,
            "Android Studio · caches (Windows)",
            Safe,
            Dir,
            Glob {
                base: "~/AppData/Local/Google",
                pat: "AndroidStudio*",
            },
            "IDE index and build caches, one folder per installed version.",
        ),
        r(
            Mobile,
            "Android · emulator images (Windows)",
            Careful,
            Each,
            At("~/AppData/Local/Android/Sdk/system-images"),
            "Emulator system images, 2–8 GB each.",
        ),
        // ───────────────────────────── Browsers ─────────────────────────────
        r(
            Browsers,
            "Chrome · cache (Windows)",
            Safe,
            Dir,
            Glob {
                base: "~/AppData/Local/Google/Chrome/User Data/Default",
                pat: "*Cache*",
            },
            "Page, code and GPU caches for the default profile. Logins and history \
             are stored elsewhere.",
        ),
        r(
            Browsers,
            "Chrome · shader caches (Windows)",
            Safe,
            Dir,
            Glob {
                base: "~/AppData/Local/Google/Chrome/User Data",
                pat: "*ShaderCache",
            },
            "Compiled GPU shaders.",
        ),
        r(
            Browsers,
            "Edge · cache (Windows)",
            Safe,
            Dir,
            Glob {
                base: "~/AppData/Local/Microsoft/Edge/User Data/Default",
                pat: "*Cache*",
            },
            "Page, code and GPU caches for the default profile.",
        ),
        r(
            Browsers,
            "Edge · shader caches (Windows)",
            Safe,
            Dir,
            Glob {
                base: "~/AppData/Local/Microsoft/Edge/User Data",
                pat: "*ShaderCache",
            },
            "Compiled GPU shaders.",
        ),
        r(
            Browsers,
            "Brave · cache (Windows)",
            Safe,
            Dir,
            Glob {
                base: "~/AppData/Local/BraveSoftware/Brave-Browser/User Data/Default",
                pat: "*Cache*",
            },
            "Page, code and GPU caches for the default profile.",
        ),
        r(
            Browsers,
            "Firefox · cache (Windows)",
            Safe,
            Each,
            At("~/AppData/Local/Mozilla/Firefox/Profiles"),
            "Per-profile page cache. Bookmarks, logins and history live under \
             Roaming and are untouched.",
        ),
        // ───────────────────────────── Applications ─────────────────────────
        r(
            Apps,
            "VS Code · render caches (Windows)",
            Safe,
            Dir,
            Glob {
                base: "~/AppData/Roaming/Code",
                pat: "*Cache*",
            },
            "Cache, CachedData, Code Cache, GPUCache and CachedExtensionVSIXs.",
        ),
        r(
            Apps,
            "VS Code · logs (Windows)",
            Safe,
            Dir,
            At("~/AppData/Roaming/Code/logs"),
            "Window and extension host logs.",
        ),
        r(
            Apps,
            "VS Code · workspace storage (Windows)",
            Careful,
            Each,
            At("~/AppData/Roaming/Code/User/workspaceStorage"),
            "Per-workspace state. Clearing resets open editors and extension state.",
        ),
        r(
            Apps,
            "VS Code · local history (Windows)",
            Careful,
            Each,
            At("~/AppData/Roaming/Code/User/History"),
            "The editor's own file-version history.",
        ),
        r(
            Apps,
            "Slack · caches (Windows)",
            Safe,
            Dir,
            Glob {
                base: "~/AppData/Roaming/Slack",
                pat: "*Cache*",
            },
            "Render and service-worker caches.",
        ),
        r(
            Apps,
            "Discord · caches (Windows)",
            Safe,
            Dir,
            Glob {
                base: "~/AppData/Roaming/discord",
                pat: "*Cache*",
            },
            "Render caches.",
        ),
        r(
            Apps,
            "Spotify · cache",
            Safe,
            Dir,
            At("~/AppData/Local/Spotify/Data"),
            "Streaming cache. Downloaded playlists are kept elsewhere.",
        ),
        // ───────────────────────────── Docker & containers ──────────────────
        measured(
            Containers,
            "Docker Desktop · WSL2 disk",
            "~/AppData/Local/Docker/wsl/disk/docker_data.vhdx",
            "docker system df   # then prune below; the file shrinks after Docker Desktop > Troubleshoot > Clean / Purge data",
            "Every image, container and volume lives in this one virtual disk. \
             Deleting it by hand destroys all of them at once, so it is reported, \
             never removed. Pruning is what frees space inside it.",
        ),
        // ───────────────────────────── System junk ──────────────────────────
        r(
            System,
            "User temp files",
            Rebuildable,
            Clear,
            At("~/AppData/Local/Temp"),
            "Installer and application scratch space. Files a running program holds \
             open are skipped and reported.",
        ),
        r(
            System,
            "Crash dumps",
            Safe,
            Clear,
            At("~/AppData/Local/CrashDumps"),
            "Process memory dumps from crashed applications. Often hundreds of MB each.",
        ),
        r(
            System,
            "Windows Error Reporting",
            Safe,
            Clear,
            At("~/AppData/Local/Microsoft/Windows/WER"),
            "Queued and archived crash reports.",
        ),
        r(
            System,
            "Thumbnail cache",
            Safe,
            Item,
            Glob {
                base: "~/AppData/Local/Microsoft/Windows/Explorer",
                pat: "thumbcache_*",
            },
            "Explorer preview thumbnails. Rebuilt on demand; Explorer holds them open, \
             so some may be skipped until it restarts.",
        ),
        r(
            System,
            "Internet cache",
            Safe,
            Clear,
            At("~/AppData/Local/Microsoft/Windows/INetCache"),
            "Cached web content for Windows components and legacy apps.",
        ),
        r(
            System,
            "DirectX shader cache",
            Safe,
            Clear,
            At("~/AppData/Local/D3DSCache"),
            "Compiled shaders. Rebuilt the next time a game or app needs them.",
        ),
        r(
            System,
            "NVIDIA shader caches",
            Safe,
            Dir,
            Glob {
                base: "~/AppData/Local/NVIDIA",
                pat: "*Cache",
            },
            "DXCache and GLCache. Rebuilt on demand.",
        ),
        r(
            System,
            "AMD shader caches",
            Safe,
            Dir,
            Glob {
                base: "~/AppData/Local/AMD",
                pat: "*Cache",
            },
            "DxCache, GLCache and VkCache. Rebuilt on demand.",
        ),
        // ───────────────────────────── Downloads clutter ────────────────────
        r(
            Downloads,
            "Windows installers",
            Rebuildable,
            Clear,
            Files {
                base: "~/Downloads",
                exts: &["msi", "msix", "msixbundle", "appx", "appxbundle"],
                depth: 2,
                min_mb: 20,
                older_days: 7,
            },
            "Installer packages over 20 MB, older than a week. The apps are installed; \
             these are the wrappers.",
        ),
        r(
            Downloads,
            "Setup executables",
            Careful,
            Clear,
            Files {
                base: "~/Downloads",
                exts: &["exe"],
                depth: 2,
                min_mb: 50,
                older_days: 30,
            },
            "Large .exe files older than a month. Most are installers, but a portable \
             app looks the same — check before selecting.",
        ),
        // ───────────────────────────── Needs Terminal ───────────────────────
        advise(
            "Windows component store",
            "Dism.exe /Online /Cleanup-Image /StartComponentCleanup   # elevated",
            "Superseded system updates kept in WinSxS. Often several GB. Run it from \
             an administrator terminal; add /ResetBase only if you will never uninstall \
             an update.",
        ),
        advise(
            "Disk Cleanup · system files",
            "cleanmgr /sageset:1 ; cleanmgr /sagerun:1",
            "Windows Update downloads, delivery optimisation files, and a previous \
             Windows installation (Windows.old, 10+ GB). Pick the boxes once with \
             /sageset, then run.",
        ),
        advise(
            "Recycle Bin",
            "Clear-RecycleBin -Force   # PowerShell",
            "Deleted files across every drive. Lives outside your profile, so it is \
             never touched directly.",
        ),
        advise(
            "Hibernation file",
            "powercfg /hibernate off   # elevated",
            "hiberfil.sys is typically 40–75% of RAM. Turning hibernation off also \
             disables Fast Startup.",
        ),
        advise(
            "WSL virtual disks",
            "wsl --shutdown ; Optimize-VHD -Path <ext4.vhdx> -Mode Full   # elevated",
            "A WSL distribution's disk grows but never shrinks on its own. Free space \
             inside the distro first, then compact the .vhdx. Locate it with: \
             Get-ChildItem $env:LOCALAPPDATA\\Packages -Recurse -Filter ext4.vhdx",
        ),
        advise(
            "Scoop cache",
            "scoop cache rm * ; scoop cleanup *",
            "Downloaded installers and superseded app versions.",
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The literal `At` path of a rule, for pinning exactly where one points.
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    fn literal_path(rule: &Rule) -> Option<&'static str> {
        match &rule.find {
            Finder::At(p) => Some(p),
            _ => None,
        }
    }

    #[test]
    fn catalog_is_never_empty() {
        assert!(!catalog().is_empty(), "the catalog must never be empty");
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn linux_catalog_is_populated_and_covers_every_section() {
        let rules = catalog();
        assert!(!rules.is_empty(), "the Linux catalog must not be empty");
        // Every section the Linux build promises content for, from AI agents
        // down to Needs Terminal, must have at least one entry.
        for cat in CATS {
            assert!(
                rules.iter().any(|r| r.cat == *cat),
                "Linux catalog is missing the {cat:?} section"
            );
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn macos_only_advisories_are_not_in_the_linux_catalog() {
        let labels: Vec<&str> = catalog()
            .iter()
            .filter(|r| r.act == Act::Advise)
            .map(|r| r.label)
            .collect();
        for mac_only in ["Time Machine", "Homebrew", "iOS", "Unified system log"] {
            assert!(
                !labels.iter().any(|l| l.contains(mac_only)),
                "macOS-only advisory leaked into the Linux catalog: {mac_only}"
            );
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn linux_yarn_cache_uses_the_lowercase_xdg_path() {
        // Yarn classic on Linux caches under the lowercase XDG name. Linux
        // filesystems are case-sensitive, so the macOS casing
        // (`~/.cache/Yarn`) never matched anything.
        let rules = catalog();
        let yarn = rules
            .iter()
            .find(|r| r.label == "Yarn cache")
            .expect("the Linux catalog should have a Yarn entry");
        assert_eq!(literal_path(yarn), Some("~/.cache/yarn"));
        assert!(
            !rules
                .iter()
                .any(|r| literal_path(r) == Some("~/.cache/Yarn")),
            "the macOS-cased Yarn path must not appear in the Linux catalog"
        );
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn linux_trash_rules_clear_files_and_info_but_keep_the_folders() {
        // Emptying only Trash/files leaves the .trashinfo records behind, and
        // file managers then show ghost entries. But `Clear` removes every
        // child of its target, so pointing it at the Trash folder itself would
        // delete files/ and info/ too. Two rows, one per folder.
        let rules = catalog();
        for sub in ["files", "info"] {
            let want = format!("~/.local/share/Trash/{sub}");
            let rule = rules
                .iter()
                .find(|r| literal_path(r) == Some(want.as_str()))
                .unwrap_or_else(|| panic!("missing Trash rule for {want}"));
            assert_eq!(rule.act, Act::Clear, "{want} must keep the folder itself");
        }
        assert!(
            !rules
                .iter()
                .any(|r| literal_path(r) == Some("~/.local/share/Trash")),
            "a Clear on the Trash folder itself would delete files/ and info/"
        );
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn macos_catalog_keeps_its_entries() {
        // The behavior the Linux port promises not to change: the macOS
        // catalog stays populated, section by section.
        let rules = catalog();
        assert!(!rules.is_empty(), "the macOS catalog must not be empty");
        for cat in CATS {
            assert!(
                rules.iter().any(|r| r.cat == *cat),
                "macOS catalog is missing the {cat:?} section"
            );
        }
        for expected in ["Xcode · derived data", "Time Machine local snapshots"] {
            assert!(
                rules.iter().any(|r| r.label == expected),
                "macOS entry missing: {expected}"
            );
        }
        let trash = rules
            .iter()
            .find(|r| r.label == "Trash" && r.cat == Cat::System)
            .expect("the macOS catalog should have a Trash entry");
        assert_eq!(literal_path(trash), Some("~/.Trash"));
    }
}

#[cfg(all(test, target_os = "windows"))]
mod windows_tests {
    use super::*;

    #[test]
    fn macos_only_advisories_are_not_in_the_windows_catalog() {
        let labels: Vec<&str> = catalog()
            .iter()
            .filter(|r| r.act == Act::Advise)
            .map(|r| r.label)
            .collect();
        for mac_only in ["Time Machine", "Homebrew", "iOS", "Unified system log"] {
            assert!(
                !labels.iter().any(|l| l.contains(mac_only)),
                "macOS-only advisory leaked into the Windows catalog: {mac_only}"
            );
        }
    }

    #[test]
    fn windows_catalog_is_present_and_every_path_is_in_the_profile() {
        let rules = catalog();
        assert!(rules.iter().any(|r| r.label == "User temp files"));
        for rule in &rules {
            if let Finder::At(p) | Finder::Glob { base: p, .. } = &rule.find {
                if p.is_empty() {
                    continue;
                }
                assert!(
                    p.starts_with("~/"),
                    "{}: rule path must live under ~: {p}",
                    rule.label
                );
                assert!(!p.contains('\\'), "{}: use `/` in rule paths", rule.label);
            }
        }
    }
}
