---
id: MAP-002
title: SHMD and INI input line coverage
category: game
status: todo
priority: p2
depends_on: [MAP-001]
evidence:
  - crates/fiesta-map/src/lib.rs
  - docs/formats/map.md
  - docs/generated/FORMAT_COVERAGE.md
  - tools/mapreport/src/main.rs
  - tools/verify
acceptance:
  - every SHMD line in the four mapreport fixtures is classified; shmd0_5, DataObjectLoadingEnd, DirectionLightAmbient and DirectionLightDiffuse become typed inputs or explicit markers
  - every INI key in the four fixtures is classified; PGFILE, FILE_VER, VerTexColorTexture, QuadsWide, QuadsHigh, the opening brace and the END_FILE marker are recognised
  - the directional-light values are carried as typed data with no invented render consumer; any later consumer is named with a stable fallback reason
  - fiestadump --sweep records no MAP_UNKNOWN_LINE or MAP_UNKNOWN_KEY for the four fixtures and docs/generated/FORMAT_COVERAGE.md is regenerated
  - the four mapreport fixtures still exit 0; tools/verify is green
---

# MAP-002 SHMD and INI input line coverage

## Context

`MAP-001` classified the four mapreport fixtures. Their map inputs parse well
enough for `mapreport` to exit 0, but the audited parsers still record lines
and keys they do not understand. The committed
`docs/generated/FORMAT_COVERAGE.md` lists 1,018 `MAP_UNKNOWN_LINE` and 449
`MAP_UNKNOWN_KEY` notes across the corpus.

The four fixtures contribute 16 unknown SHMD lines, 15 unknown INI keys and
26 unknown INI lines:

- SHMD, every fixture: the `shmd0_5` header line and the final
  `DataObjectLoadingEnd`, `DirectionLightAmbient` and `DirectionLightDiffuse`
  lines.
- INI, Rou/Urg/Adl: `PGFILE`, `FILE_VER`, `VerTexColorTexture`, `QuadsWide`
  and `QuadsHigh` are unknown keys; every `{` layer opener and the final
  `#END_FILE` are unknown lines. Eld has an empty INI.

This is a trace gap, not a reason to change the authored files. The parser
must classify what the client authored, and it must not turn an unknown line
into an invented value.

## Scope

- Recognise the `shmd0_5` version header and `DataObjectLoadingEnd` as typed
  markers, not as scene content.
- Carry `DirectionLightAmbient` and `DirectionLightDiffuse` as typed colour
  fields. The old map layer never consumed them; do not invent a renderer.
- Recognise the INI metadata keys `PGFILE`, `FILE_VER`, `VerTexColorTexture`,
  `QuadsWide` and `QuadsHigh`. `VerTexColorTexture` is an authored path;
  `QuadsWide/QuadsHigh` are authored integers; `PGFILE` and `FILE_VER` are
  metadata.
- Recognise the `{` layer opener and the `#END_FILE` marker so neither is
  reported as an unknown line.
- Add tests that pin the four fixture shapes and the unknown-line reason
  behaviour for genuinely unknown input.

## Data

- `fiesta_map::parse_shmd_audited` and `fiesta_map::parse_ini_audited`.
- `docs/formats/map.md` for the current key and section contract.
- `tools/fiestadump` calls the same audited parsers and produces
  `docs/generated/FORMAT_COVERAGE.md`.
- `tools/mapreport` is the four-fixture check.

## Rules

- Do not consume a value in the renderer because it was parsed. A parsed
  field with no measured consumer stays typed and documented as such.
- Do not change a fixture to make the report clean. The client files are the
  input.
- An unknown line that is not one of the measured shapes stays
  `MAP_UNKNOWN_LINE`. Do not convert it to a default.
- The generated report is committed when the sweep changes.

## Observable step

For each of `eld`, `rou`, `urg` and `adl`, the SHMD and INI rows in
`docs/generated/FORMAT_COVERAGE.md` contain no `MAP_UNKNOWN_LINE` or
`MAP_UNKNOWN_KEY`. The four `mapreport` runs still exit 0. A trace or unit
test names the typed `shmd0_5`, `DataObjectLoadingEnd`, directional-light and
INI metadata fields.

## Out of scope

- The map scene, terrain render, collision and player. They are `GAME-005`
  and `GAME-006`.
- A directional-light renderer. It needs a measured consumer; this task only
  carries the authored values. The consumer is `MAP-006`.
- Other corpus map families (`resmap/IDField`, `KQ_Gate5` and similar). They
  stay visible in the generated report until their own task.
- Any `game/` code.

## Acceptance

- Every line and key named above is typed or explicitly marked.
- The four fixture rows in the generated report have no unknown line or key.
- The directional-light values have no invented renderer.
- `mapreport` exits 0 for all four fixtures and `tools/verify` is green.
