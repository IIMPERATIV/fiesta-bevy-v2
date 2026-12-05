---
id: DOCS-002
title: Public repo surface and SHN rescue location
category: project
status: done
priority: p2
depends_on: []
evidence:
  - .gitignore
  - docs/research/shn-rescue/FINDINGS.md
  - docs/research/README.md
  - docs/formats/quest.md
acceptance:
  - AGENTS.md and .opencode/commands are no longer tracked; local copies remain and .gitignore covers them
  - reference/shn-rescue is moved to docs/research/shn-rescue with UTF-8 FINDINGS.md and no absolute user path
  - active docs point to docs/research/shn-rescue and no active doc claims a tracked reference/ tree
  - the .github/workflows decision is recorded separately with its CI and badge impact
  - cargo run -p taskboard -- --check and tools/verify are green
---

# DOCS-002 Public repo surface and SHN rescue location

## Context

The GitHub tree still exposes local agent configuration that has no value for
other users:

- `AGENTS.md` contains the global OpenCode path
  `C:\Users\Fuchs\.config\opencode\AGENTS.md`.
- `.opencode/commands/` contains the local commander and worker agent prompts.

The only tracked content under `reference/` is the SHN rescue note:

- `reference/shn-rescue/FINDINGS.md`
- `reference/shn-rescue/decode.py`

The note is referenced from `docs/formats/quest.md` and belongs with the other
client evidence under `docs/research/`. The file is CP1252 encoded and contains
an absolute `C:\Users\Fuchs\...` path.

## Scope

- Remove `AGENTS.md` and `.opencode/commands/` from the tracked tree, keep the
  local files and ignore them.
- Move `reference/shn-rescue/` to `docs/research/shn-rescue/`.
- Convert `FINDINGS.md` to UTF-8 and replace the absolute client path with a
  portable placeholder.
- Update active docs that point at `reference/` or `reference/shn-rescue/`.
- Leave `.github/workflows/` untouched. Its removal would disable the `verify`
  CI job and freeze the dynamic badges; that decision needs its own approval.

## Verification

- `git ls-files` has no `AGENTS.md`, no `.opencode/commands/` and no tracked
  `reference/` path.
- `docs/research/shn-rescue/FINDINGS.md` is valid UTF-8 and contains no
  `C:\Users\`.
- `docs/formats/quest.md` and `docs/research/README.md` point at the new path.
- `cargo run -p taskboard -- --check` is green.
- `VERIFY_LIGHT=1 tools/verify` is green.

## Out of scope

- Deleting or ignoring `.github/workflows/`.
- A blanket `tools/` ignore; the tool audit is `TOOLS-002`.
- A workspace crate audit; that is `PROJECT-001`.
- Rewriting old commits that still contain the removed paths.
