# Project category

Architecture, docs, research, tools and closed project-level slices.

## Sub-areas

- Docs: active rules, architecture, format references, research, generated
  reports and the archive.
- Tools: `verify`, `fiestadump`, `nifaudit`, `taskboard`, `nifdump`,
  `shndump`, `sounddump` and `mapreport`.
- Research: the binary evidence work list.
- Closed project slices: F2 and F3.

## Closed project slices

- `Done/F2-authored-link-layer.md`: one typed `ValueSource<T>` carrier, all
  marked tweaks resolved or explained.
- `Done/F3-nif-reads-out-of-game.md`: no NIF parser reads in `game/`.
- `Done/DOCS-001-archive-and-links.md`: docs link check and archive decision.
- `Done/TOOLS-001-task-index-and-gate.md`: task board validation and roadmap
  generation.
- `TOOLS-002` to `TOOLS-006`, `PROJECT-001`, `PROJECT-002`, `DOCS-002` and
  `RESEARCH-001` are Done; the Tasks list below is the full record.

## Docs

- Active rules: `docs/tasks/README.md`.
- Architecture contract: `docs/architecture/scene-runtime.md`.
- Content profiles and asset IDs: `docs/architecture/content-profiles.md`.
- Format references: `docs/formats/`.
- Research and evidence: `docs/research/`.
- Generated reports: `docs/generated/`.
- Historical archive: `docs/archive/` and the `reference/v1` git tag.
- SHN rescue notes: `docs/research/shn-rescue/`.
- `docs/specs/` is closed and contains only a signpost.

## Tools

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
- `tools/README.md` inventories every tracked tool and the portable
  `FIESTA_*` invocation; defaults are `$HOME`-relative.

## Research

- `docs/research/binary-evidence.md` is the work list for values extracted
  from the 2015 client and the server executables.
- W1-2008, W1-2015, W12a and the W12 audit items are done. `RESEARCH-001` is
  closed.
- W12f: `docs/research/lua-host-api.md` (98 typed plus 18 binary-only `c*`
  names).
- W12d: `docs/formats/shader-library.md` (shader and render-state inventory).
- W12b/c: `docs/research/camera-light-fog.md` (camera, lighting and fog rules;
  the unproven `cCameraEffect`/`CameraShake` and `fogon`/`fogoff` gaps stay
  explicit).
- W12e: `docs/research/startup-loading.md` section 5 (per-zone loading paths).

## Tasks

- `DOCS-002` public repo surface and SHN rescue location (Done).
- `TOOLS-002` tool inventory and personal path removal (Done).
- `TOOLS-003` taskboard evidence must be tracked (Done).
- `TOOLS-004` build time and debug artifact control (Done).
- `TOOLS-005` CI corpus fixture environment gate (Done).
- `TOOLS-006` verify latency: CI cache and fast local mode (Done).
- `PROJECT-001` workspace crate usage audit (Done).
- `PROJECT-002` content profile and asset ID contract (Done).
- `RESEARCH-001` remaining binary evidence items (Done).

## Rules

- A project-level decision that changes the architecture gets its own task in
  this folder. Do not reopen a closed task. Write a new task and link the old
  one.
- No deletion. Obsolete documents move to `docs/archive/` with a date and a
  reason.
- Active docs link to the task board, not to closed specs.
- Generated docs are never edited by hand.
- A tool that checks a rule fails with a non-zero exit code.
- `ValueSource::Measured` only with a recorded evidence path.
- Values from different client profiles never mix.
- No patching, no code copying. Values and formulas only, re-implemented
  clean-room.
- Websearch may be used for tool and library references. Cite the URL; it is
  not project evidence and never replaces the corpus or `tools/verify`.
