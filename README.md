# dustoff

**Deep storage cleaner for macOS, Linux and Windows with a terminal UI.**

Most disk cleaners for developers stop at `node_modules` and `target`. Those are
rarely where the space went. On a working Mac the real weight sits in places you
never open: a Go build cache that is never evicted, four Java language-server
workspaces, a browser cache measured in gigabytes, iOS device symbol sets, and —
increasingly — whatever your coding agents have been writing down all year.

dustoff knows **160 of those places**, asks your container daemon what *it* can
free, and lists **8 more** that only a Terminal command can reach. It measures
everything in parallel, rates each entry by what you actually lose, and deletes
nothing until you say so.

<img width="1280" height="779" alt="2026-11-05 09 31 10" src="https://github.com/user-attachments/assets/65f23f0b-e81a-4777-826a-01627a165642" />
<img width="1280" height="779" alt="2026-11-05 09 31 20" src="https://github.com/user-attachments/assets/a65879d0-f64b-44e5-9494-7bf58871a876" />




```
  dustoff   31.7 G reclaimable  ·  64 items  ·  9.97 G selected in 2 items
  disk  412 G used of 994 G  ·  582 G free   mode: trash
  ████████████████████████████████████░░░░░░░░░░░░░░  71% full
────────────────────────────────────────────────────────────────────────────
╭ categories ────────────────╮╭ Build & package caches  ·  8.38 G ─────────╮
│  ◆ AI agents & cop…  19.9 G││  ◉ ██████████   6.60 G safe    Go · build  │
│ ▌⬢ Build & package…  8.38 G││  ○ ▍·········    220 M safe    Eclipse JDT │
│  ◉ Browsers          3.36 G││  ○ ▎·········    187 M safe    Eclipse JDT │
│  ⬟ System junk        732 K││  ○ ██▏·······   1.38 G rebuild Cargo · reg │
│  ⚙ Needs Terminal         —││                                            │
╰────────────────────────────╯╰────────────────────────────────────────────╯
╭ detail ──────────────────────────────────────────────────────────────────╮
│  ~/Library/Caches/go-build   48,211 files                                │
│  Compiled package objects. Uncapped and never evicted — routinely the     │
│  single largest folder on a Go developer's machine.                      │
╰──────────────────────────────────────────────────────────────────────────╯
 space select  a category  A recommended  d clean  t mode  / find  ? help
```

## Why another cleaner

[kondo](https://github.com/tbillington/kondo) is excellent at what it does, and
`cruft` and `chaff` cover similar ground. All three are **project** cleaners:
point them at a directory, they reclaim build artifacts.

dustoff is a **machine** cleaner. Stale project directories are one of its ten
categories, not the whole product. The other nine are the ones that quietly add
up — and the AI-agent and container categories are not covered by any of them.

## Install

Needs Rust 1.88 or newer. If you don't have it:

```sh
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

Then:

```sh
git clone https://github.com/enochCodes/dustoff.git
cd dustoff
cargo build --release
cp target/release/dustoff /usr/local/bin/
```

On Windows (PowerShell), with the [MSVC build tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) and Rust installed:

```powershell
git clone https://github.com/enochCodes/dustoff.git
cd dustoff
cargo build --release
Copy-Item target\release\dustoff.exe $env:USERPROFILE\.cargo\bin\
```

## Use

```sh
dustoff                          # interactive. Dry run until you press t.
dustoff --scan                   # ranked report, no interface, no deletion
dustoff --scan --verbose         # ...with every individual path
dustoff --scan --json            # one JSON document, for AI agents and scripts
dustoff --history                # what was removed, and when
dustoff --clean                  # show the recommended set; still a dry run
dustoff --clean --trash          # move the recommended set to the Trash (asks first)
dustoff --clean --permanent -y   # no prompt. For a cron job you trust.
```

`--clean` only ever selects `safe` and `rebuild` items. A scripted run can never
touch anything marked `careful`, by construction.

### Using dustoff from an AI agent

dustoff is built to be driven by agents as well as people. `--scan --json`
prints one document with every finding, its risk level, the action it would
take, and whether the safety layer blocked it; nothing is deleted. Point your
agent at [`llms.txt`](llms.txt) for the rules it should follow (preview first,
prefer `--trash`, never touch `careful` items).

### Protecting paths

List anything dustoff must never touch in `~/.config/dustoff/protect.txt`, one
path per line (`~/` allowed, `#` for comments):

```
# keep the model I fine-tune against
~/.cache/huggingface/hub/models--acme--my-base-model
```

The safety layer checks it on every path, in both directions: a path inside a
protected one is refused, and so is a folder that *contains* one, since deleting
the folder would delete what you asked to keep. A protected row shows up as
blocked, with the reason.

### Operations log

Every removal is appended to `~/.config/dustoff/operations.log` (tab-separated:
time, mode, bytes, label, path). Read it with `dustoff --history`. It is best
effort and never fails a clean; set `DUSTOFF_NO_OPLOG=1` to turn it off.

### Keys

| key | |
|---|---|
| `↑ ↓` / `j k` | move |
| `← →` / `h l` / `tab` | switch pane |
| `space` | select the highlighted item |
| `a` | select everything in this category |
| `A` | select all safe + rebuild items, everywhere |
| `n` | clear the selection |
| `d` | clean the selection (asks first) |
| `t` | cycle dry run → trash → permanent |
| `c` | copy a Needs-Terminal command to the clipboard |
| `/` | filter by name or path |
| `r` | rescan |
| `g` / `G` | top / bottom |
| `q` | quit |

## Risk levels

Every entry carries one, and rows are coloured by it.

| | |
|---|---|
| **safe** | Pure cache. Costs a cold start and nothing else. |
| **rebuild** | Re-downloads or recompiles. Costs time and bandwidth, never data. |
| **careful** | Session transcripts, Xcode archives, simulator devices, local models. Things you might actually want. Never auto-selected. |
| **⊘** | Refused by the safety layer. Shown so you know it was considered, never deletable. |

Rows marked `▷` run a command against a container daemon instead of removing a
path. Those are never recoverable, in any mode — there is no Trash inside a VM —
and the confirmation says so.

## What it covers

**AI agents & copilots** — Claude Code (telemetry, shell snapshots, todos, node
cache, and separately its session transcripts), Claude Desktop, Codex, Gemini
CLI, Copilot, Cline, Cursor, Windsurf, Antigravity, Continue, Zed, ChatGPT
desktop, Ollama and LM Studio model stores, Hugging Face / PyTorch / Whisper
caches.

**Build & package caches** — Go build and module caches, gopls, goimports,
golangci-lint, Cargo, Gradle, npm, pnpm, Yarn, Bun, Deno, Maven, pub, pip, uv,
Composer, Puppeteer, Playwright, Prisma, Zig, SwiftPM, RubyGems, Hex, NuGet,
node-gyp, Electron, Next.js SWC, Turborepo, TypeScript, Eclipse JDT workspaces,
C/C++ IntelliSense, Bazel, SonarLint.

**Xcode, iOS & Android** — DerivedData, device symbol sets, archives, simulator
caches and devices, Android emulator images and AVDs, Android Studio, JetBrains.

**Browsers** — Brave, Chrome, Safari, Firefox, Arc, Edge. Caches only; profiles,
history and logins are never in scope.

**Applications** — VS Code, Slack, Discord, Spotify, Raycast, Postman, Figma,
Notion, Docker Desktop logs.

**Docker & containers** — the usual biggest offender, and the one a file-based
cleaner cannot touch. On macOS every image, layer and volume lives inside a
single sparse disk image, so deleting host files reclaims nothing. dustoff runs
`docker system df`, shows what the daemon reports as reclaimable, and offers the
matching prune for each bucket:

| bucket | command | risk |
|---|---|---|
| Build cache | `docker builder prune -a -f` | rebuild |
| Stopped containers | `docker container prune -f` | rebuild |
| Unused images | `docker image prune -a -f` | careful |
| Unused volumes | `docker volume prune -a -f` | **careful** |

Volume pruning can destroy data — a database in a volume whose container was
removed is exactly what it deletes — so it is marked `careful`, never selected by
`A` or `--clean`, and called out by name in the confirmation.

Host-side files are covered too: Docker Desktop logs and caches, Docker Scout's
database, OrbStack logs, minikube's cached ISOs and cluster disks, Vagrant boxes,
and Colima, Lima, Podman and Rancher Desktop VM images. The Docker Desktop and
OrbStack disk images themselves are measured and reported but never deleted —
removing them by hand destroys every image and volume at once.

If Docker is not installed or not running, the probe yields nothing and the
category simply does not appear.

**System junk** — Trash, logs, crash reports, saved application state, QuickLook
thumbnails, Mail downloads, `.DS_Store` litter.

**Downloads clutter** — installers over 20 MB older than a week, large disk
images older than a month, aborted transfers. Age and size thresholds mean this
morning's download is never in the list.

**Stale project artifacts** — `node_modules`, Rust `target`, `.next`, `dist`,
`build`, `.turbo`, `Pods`, `.dart_tool` in repositories untouched for 90+ days,
plus Python caches at any age.

**Needs Terminal** — real space that a cleaner should not take on itself: Time
Machine local snapshots, the Docker/OrbStack disk image, simulator runtimes,
Homebrew's cache, the unified log store, old iOS device backups. These show the
exact command; `c` copies it.

## Safety

One module, [`src/danger.rs`](src/danger.rs), decides whether any path may be
touched, and every destructive path in the program goes through it. The rule
catalog is treated as data that might be wrong.

- Paths must be absolute, must contain no `..`, and must live under `$HOME` or
  `/Volumes` (macOS). On Windows, only the user profile — other drives are never touched.
- A whole-directory delete must be at least two levels below `$HOME`, so a
  malformed rule cannot resolve to `~/Library` or `~/.cargo`.
- Whole-directory deletes additionally refuse anything inside `Documents`,
  `Desktop`, `Pictures`, `Movies`, `Music`, `Public` or `Applications`. Typed
  finders may still look inside those for an exact filename — that is how
  `.DS_Store` gets cleaned without putting documents at risk.
- A hard deny-list covers `.ssh`, `.gnupg`, `.aws`, `.kube`, keychains, any path
  containing `credentials`, `.npmrc`, `.git-credentials`, iCloud Drive, the
  Windows credential vault, DPAPI keys and certificate stores, private
  keys and certificates. Claude Code's `.credentials.json` and `~/.mcp-auth` are
  explicitly out of reach.
- Symlinks are never followed, when sizing or when deleting.
- The container prunes are the one thing that is not a path delete. Their argv is
  a compile-time constant, passed straight to `exec` — there is no shell, and
  nothing from the filesystem or the daemon is ever interpolated into a command.
- Every path is vetted twice: once when found, again immediately before removal,
  because a list built minutes ago may be stale.
- Failures are reported, never swallowed.

Default mode is a dry run. `t` cycles to Trash, which is recoverable; a second
press reaches permanent deletion, and the confirmation says so plainly and lists
any `careful` items in the selection.

## Tests

```sh
cargo test
```

40+ tests covering the safety rails (traversal, secrets, containment, shallow
paths), the scanner (sizing, age filters, missing paths), deletion semantics
(dry run touches nothing, clear-contents keeps the folder, read-only Go module
trees are removable, paths outside `$HOME` are refused even when passed in
directly), and the interface (renders at 20×8 through 300×90 without panicking,
every overlay, selection rules, filtering), plus the Docker layer (size parsing,
table parsing, malformed output yielding nothing rather than wrong numbers, and
the guarantee that volume pruning is never auto-selected).

## Contributing

See the [roadmap](ROADMAP.md) for where the project is going.

The catalog in [`src/rules.rs`](src/rules.rs) is plain data — adding a tool is a
few lines, and new entries are very welcome. A rule needs a category, an honest
risk level, and a one-sentence explanation of what is lost. Please don't widen
`danger.rs` to make a rule fit; if the safety layer refuses your path, the rule
is probably too broad.

`cargo fmt` and `cargo clippy --all-targets` should both be clean.

## Notes

macOS reports purgeable space lazily. After a large clean, About This Mac can
lag the real number by several minutes; `df -h /` is immediate.

Windows support covers the per-user catalog under `AppData\Local` and
`AppData\Roaming`: package-manager and toolchain caches, Chromium, Edge, Brave
and Firefox caches, Electron apps, shader and crash caches, Docker Desktop's
WSL2 disk (reported, never deleted), and installers in Downloads. System-wide
space — the component store, `Windows.old`, hibernation file, Recycle Bin — is
listed under Needs Terminal with the command to run, because it needs
elevation. In Trash mode, deletions go to the Recycle Bin. Files a running
program holds open are skipped and reported as failures rather than retried.

Linux is supported: the XDG cache and config paths are in the catalog, the
macOS-only advisories are compiled out, and the safety layer is
platform-independent. External volumes mounted under `/media`, `/mnt` or
`/run/media` are not scanned yet.

## License

MIT. See [LICENSE](LICENSE).
