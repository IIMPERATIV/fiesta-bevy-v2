# Fiesta port: agent rules

The global rules in `C:\Users\Fuchs\.config\opencode\AGENTS.md` still apply.
This file adds the project work queue.

## Work queue

- `docs/tasks/` is the only active work queue. `docs/specs/` is closed and
  contains only a signpost.
- Read `docs/tasks/README.md` and the category `README.md` before touching
  code.
- A task file is the only work order. Do not implement a topic that has no
  task file.
- The ordered ToDo list is `docs/tasks/ROADMAP.md`.

## Task rules

- Every task has frontmatter: id, title, category, status, priority,
  depends_on, evidence, acceptance.
- `ToDo/` is open, `Done/` is closed. The frontmatter `status` is the state.
- A task moves to `Done/` only when every acceptance item is met, the evidence
  is linked and `tools/verify` is green.
- After moving a task, run `cargo run -p taskboard -- --write` and commit the
  regenerated `docs/tasks/ROADMAP.md`.
- Do not change another task's scope. If a task is wrong, write the conflict in
  the task and stop.
- Do not invent a value, a unit or a scene-specific rule. A missing authored
  link is a typed error or a marked fallback.
- Do not delete files. Obsolete documents move to `docs/archive/` with a date
  and a reason.

## Engine rules

- `game/` composes. It never reads NIF or SHN blocks. `tools/check_game_layering`
  enforces this.
- Engine semantics live in `fiesta-runtime`. No scene-specific repair.
- The NIF audit manifest `tools/nifaudit/src/specs.rs` is the coverage
  authority. A stage claim without a code path is a defect.
- After a NIF change, update the manifest and regenerate
  `docs/generated/NIF_TRANSLATION_AUDIT.md`.
- `tools/verify` is the only acceptance command. It runs the layering guard,
  the task board check, the build, the tests, the corpus sweep and the NIF
  audit.

## Order

1. The gate tasks `RUNTIME-001`, `TOOLS-001` and `DOCS-001` are done. They stay
   in `docs/tasks/*/Done/`.
2. NIF render state, then texture slots, texture effects and lights.
3. NIF animation, then particles, then scene structure.
4. System audits, then the gameplay rebuild.

The full order is in `docs/tasks/README.md`.
