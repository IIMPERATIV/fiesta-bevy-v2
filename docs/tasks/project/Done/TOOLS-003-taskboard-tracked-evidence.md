---
id: TOOLS-003
title: Taskboard evidence must be tracked
category: project
status: done
closed: 2026-12-05
priority: p2
depends_on: [TOOLS-001]
evidence:
  - tools/taskboard/src/main.rs
  - tools/verify
  - docs/tasks/README.md
acceptance:
  - taskboard rejects an evidence path that exists on disk but is not tracked by git, with a clear error
  - directory evidence paths still pass when at least one tracked file is below them
  - a unit test covers a tracked file, a tracked directory, an untracked local file and an ignored local file
  - the tracked set is collected once per run, not by one git call per evidence path
  - cargo test -p taskboard, cargo run -p taskboard -- --check and tools/verify are green
---

# TOOLS-003 Taskboard evidence must be tracked

## Context

`DOCS-001` listed `AGENTS.md` as evidence. When `DOCS-002` made `AGENTS.md`
local-only, the local `taskboard --check` stayed green because the file still
existed on disk. CI failed on the same commit because only tracked files exist
in the checkout:

```
docs/tasks/project/Done/DOCS-001-archive-and-links.md: missing evidence 'AGENTS.md'
```

`ca167b4` removed the stale evidence path, but the validator still accepts any
file that exists on disk. That means a local-only file can hide the next CI
failure until after the push.

The current check is in `tools/taskboard/src/main.rs`:

```rust
for evidence in &task.evidence {
    if !root.join(evidence).exists() {
        errors.push(format!("{}: missing evidence '{}'", task.rel, evidence));
    }
}
```

## Scope

- Replace the filesystem-only check with a tracked-path check.
- Collect `git -C <root> ls-files -z` once per run and build a normalized set.
- Normalize `\` to `/`, strip a leading `./`, and reject absolute evidence
  paths with a clear error.
- Keep directory evidence working: an evidence path passes when it is a tracked
  file or when at least one tracked file lives below it. Existing tasks use
  directories such as `crates/fiesta-audio` and `game/src/menu`.
- If git is unavailable or the directory is not a work tree, fail with a clear
  message. Do not silently fall back to the filesystem check.

## Verification

- `cargo test -p taskboard` covers the helper:
  - tracked file -> pass
  - tracked directory -> pass
  - untracked local file -> fail
  - ignored local file -> fail
- A temporary ignored file listed as evidence fails `taskboard --check`.
- `cargo run -p taskboard -- --check` is green for the current board.
- `tools/verify` is green.

## Result

- `TrackedFiles::from_repo` collects `git -C <root> ls-files -z` once per run
  and stores a normalized `BTreeSet`.
- Evidence normalization accepts forward and backward separators, strips a
  leading `./`, rejects absolute, drive-prefixed and parent paths, and keeps
  directory evidence working through a tracked-file prefix.
- The error now distinguishes a path that exists locally but is not tracked
  from a path that is simply absent.
- Seven taskboard tests cover a tracked file, a tracked directory, an untracked
  local file, an ignored local file, absolute/parent paths, Windows separators
  and a non-repository directory.
- `cargo test -p taskboard`, `cargo run -p taskboard -- --check` and
  `VERIFY_LIGHT=1 tools/verify` are green.

## Out of scope

- Changing the evidence format or adding globs.
- Validating that an evidence file was changed by the task.
- Removing evidence entries from done tasks; `DOCS-001` is already fixed.
