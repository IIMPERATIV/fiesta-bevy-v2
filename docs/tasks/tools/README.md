# Tools category

## Current state

- `tools/verify` runs build, tests, the corpus sweep, the NIF audit, the task
  board check and the map checks.
- `tools/fiestadump --sweep --all` generates `docs/generated/FORMAT_COVERAGE.md`
  and `coverage.json`.
- `tools/nifaudit` generates `docs/generated/NIF_TRANSLATION_AUDIT.md` and
  `.json`.
- `tools/taskboard` validates the task board and generates
  `docs/tasks/ROADMAP.md`.
- `tools/nifdump`, `tools/shndump`, `tools/sounddump` and `tools/mapreport`
  cover the format inspection paths.

## Open

No open tools task. New tools work gets a task in this folder.

## Rules

- Generated files are never edited by hand.
- A tool that checks a rule fails with a non-zero exit code.
