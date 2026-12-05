---
id: TOOLS-002
title: Tool inventory and personal path removal
category: project
status: todo
priority: p2
depends_on: [TOOLS-001]
evidence:
  - tools/verify
  - tools/check_game_layering
  - tools/research/ni_registry.py
  - tools/research/ui_xrefs.py
  - .github/workflows/verify.yml
  - docs/research/README.md
acceptance:
  - every tool under tools/ is classified required, optional or local-only
  - no tracked tool contains a hardcoded C:\Users\... path; defaults use environment variables or $HOME and fail with a clear message when unset
  - tools/verify still runs with FIESTA_CLIENT, FIESTA_SERVER and FIESTA_LEGACY and the CI workflow stays green
  - tools is not blanket-ignored; only explicitly local-only files are ignored
  - the portable invocation is documented in docs/research/README.md or the affected format doc
---

# TOOLS-002 Tool inventory and personal path removal

## Context

The tool tree is not personal scratch space. The gate and the corpus reports
depend on it:

- `tools/verify` runs build, tests, corpus sweep, NIF audit, task board and map
  checks.
- `tools/check_game_layering` enforces the game/runtime boundary.
- `tools/taskboard` validates the task board and regenerates the roadmap.
- `tools/nifaudit` generates the NIF translation audit.
- `tools/fiestadump` generates `docs/generated/FORMAT_COVERAGE.md`.
- `tools/nifdump`, `tools/shndump`, `tools/sounddump` and `tools/mapreport`
  are the format inspection CLIs.

The personal data is in defaults, not in the tools themselves:

- `tools/verify` defaults to `C:/Users/Fuchs/Downloads/Fiesta/...`.
- `tools/research/ni_registry.py` and `tools/research/ui_xrefs.py` default to
  absolute `Fiesta.bin` paths.

A blanket `tools/` ignore would remove the gate and the generated reports from
the repository. That is not the right fix.

## Scope

- Inventory every tracked file under `tools/` and classify it.
- Replace absolute user paths with environment variables or `$HOME`-relative
  defaults; fail with a clear message when a required path is unset.
- Keep the CI invocation (`VERIFY_LIGHT=1 tools/verify`) working.
- Document the portable commands.
- If a tool is truly local-only, name it explicitly in `.gitignore`; do not
  ignore the whole tree.

## Verification

- `git grep -n -I 'C:\\Users' -- tools` returns nothing.
- `FIESTA_CLIENT=... FIESTA_SERVER=... FIESTA_LEGACY=... VERIFY_LIGHT=1 tools/verify`
  is green.
- The CI workflow still calls the same gate.
- `cargo run -p taskboard -- --check` is green.

## Out of scope

- A blanket `tools/` ignore.
- Moving tools to another crate.
- Deleting optional tools before the inventory is complete.
