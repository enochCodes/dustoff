# Roadmap

dustoff is a storage cleaner with one bet: **the machines that need cleaning
most now are the ones running AI coding agents.** Agents write transcripts,
index repositories, pull model weights, spin up worktrees and containers, and
none of them clean up after themselves. General cleaners know about
`node_modules`; they don't know what `~/.claude/projects` or an Ollama blob
store is, or which parts are safe to drop.

We look to [Mole](https://github.com/tw93/Mole) for what a good cleaner feels
like: dry-run first, a protect list, an operation log, a disk analyzer, agent
install instructions. We take its habits, not its scope. Mole is an all-in-one
Mac toolkit (uninstaller, optimizer, live monitor). dustoff stays a cleaner,
and goes deeper on the AI-agent side.

Legend: ✅ shipped · 🔨 in progress · 🔜 next · 💡 idea, not committed

## Principles

These decide what gets built, and what doesn't.

1. **Timid by default.** Scan and show; delete only when asked. Every
   destructive path goes through `danger::vet`.
2. **Honest risk.** A transcript is not a cache. Rows say what you lose, and
   anything you might want back is `careful` and never auto-selected.
3. **Agent-safe.** An agent driving dustoff gets the same rails a human does:
   it can plan and preview freely, and it cannot widen what the safety layer
   allows.
4. **No `sudo`, no system tuning.** Space that needs elevation is advice, not
   action. We don't flush DNS caches or rebuild databases.
5. **Small and fast.** One static binary, no runtime, no telemetry, no
   network calls.

## 0.3: Foundations for agents (this release)

- ✅ `dustoff --scan --json`: one stable JSON document for agents and scripts
- ✅ Protect list (`~/.config/dustoff/protect.txt`) honored by the safety layer,
  in both directions (inside a protected path, or containing one)
- ✅ Operations log and `dustoff --history`: what was removed, when, how
- ✅ Per-model rows for Hugging Face models and datasets, so you keep the ones
  you use
- ✅ More agent and tooling caches (Claude Code debug logs, pre-commit)
- ✅ `llms.txt`: how an agent should install and drive dustoff safely
- ✅ CI on macOS, Linux and Windows (fmt, clippy `-D warnings`, tests, smoke
  run including `--json`), MSRV check, advisory audit
- ✅ Prebuilt release binaries with checksums for macOS, Linux and Windows
- ✅ Linux and Windows catalogs

## 0.4: Agent hygiene

The things only an agent-aware cleaner can do.

- 🔜 **Age-aware transcripts.** `--older-than 30d` for session stores (Claude
  Code projects, Codex sessions, Gemini tmp): keep recent work, drop the tail.
  Today these are all-or-nothing `careful` rows.
- 🔜 **`dustoff agents`**: one table per agent tool: size on disk, session
  count, last used, and what is safe to drop. The answer to "where did 40 GB go
  and which agent did it?"
- 🔜 **Model store manager.** Ollama, LM Studio, Hugging Face, llama.cpp and MLX
  models listed with size and last-used time, so you can remove the ones you
  haven't touched in months.
- 🔜 **Protect from the TUI.** Press a key on a row to add it to the protect
  list, instead of editing a file.
- 🔜 **Stale agent worktrees and sandboxes.** Abandoned `.claude/worktrees`,
  agent-created git worktrees, and dev-container volumes left by finished tasks.
- 🔜 `config.toml` for thresholds (age cutoffs, size floors), with the safety
  layer still the final word.
- 🔜 Exit codes and `--max-risk safe|rebuild` for unattended runs.

## 0.5: Agent-native

Make dustoff something an agent calls, not something it shells out to blindly.

- 🔜 **Plan, then apply.** `dustoff plan --json > plan.json` writes the exact
  items proposed; `dustoff apply plan.json` removes only those, re-vetting every
  path first. An agent proposes, a human (or policy) approves, the plan is the
  contract.
- 🔜 **MCP server** (`dustoff mcp`): read-only `scan`, `explain` and `history`
  tools; a separate `apply` tool that accepts only a previously produced plan.
  Dry run is the default and cannot be turned off from the tool arguments.
- 🔜 **Skills and plugins** for Claude Code, Codex and Cursor, so installing
  dustoff in an agent is one command and it always previews first.
- 💡 A `--explain <label>` mode that returns what a row is, what regenerates
  it, and what you lose. For agents answering "is this safe to delete?"

## 0.6: Privacy and trust

Agent transcripts are a record of everything you pasted into a chat.

- 💡 **Transcript privacy report:** flag sessions that appear to contain
  secrets (keys, tokens) so you can delete exactly those, locally, without
  anything leaving the machine.
- 💡 Verified-delete mode: overwrite-then-unlink for the rows where that
  matters.
- 💡 Signed release artifacts and a documented reproducible build.

## 0.7: Breadth

- 💡 More agents as they appear: Aider, Goose, Amp, Kiro, Warp, Copilot CLI,
  Zed AI. Each is a few lines in the catalog; contributions welcome.
- 💡 Browser profiles beyond `Default`; Flatpak and Snap locations on Linux;
  WSL distribution disks on Windows.
- 💡 Packaging: Homebrew, winget, Scoop, AUR, Nix.
- 💡 `dustoff completion` for bash, zsh, fish and PowerShell.
- 💡 Self-update that respects how it was installed.

## Later

- 💡 **Disk analyzer.** A scoped explorer, starting from the agent and tool
  directories rather than the whole disk (Mole's `analyze`, narrowed).
- 💡 **Scheduled runs.** A documented, safe `--clean --trash --yes` recipe for
  cron, systemd timers and Task Scheduler, with the operations log as the audit
  trail.
- 💡 Uninstall leftovers for agent apps (Cursor, Windsurf, Claude Desktop).

## Not planned

- System "optimization" (DNS flush, database rebuilds, service refreshes).
- A live system monitor.
- Anything that runs as root.
- Telemetry of any kind.

## How to help

The catalog in [`src/rules.rs`](src/rules.rs) is plain data, and new agents and
tools are the quickest contribution. Pick a 💡 and open an issue first if it is
bigger than a rule; run `cargo fmt`, `cargo clippy --all-targets` and
`cargo test` before a PR (CI runs them on three platforms).
