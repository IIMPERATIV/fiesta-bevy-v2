---
id: NIF-P11.2
title: Runtime visibility for skips, fallbacks and orphan blocks
category: nif
status: done
priority: p2
depends_on: []
evidence:
  - crates/fiesta-runtime/src/scene_build.rs
  - crates/fiesta-runtime/src/nif_extras.rs
  - crates/fiesta-nif/src/file.rs
  - crates/fiesta-nif/src/manifest.rs
  - tools/nifaudit/src/main.rs
  - docs/generated/NIF_TRANSLATION_AUDIT.md
  - docs/generated/NIF_EXTRAS.md
acceptance:
  - the startup trace always prints a skip/fallback summary (LOD skips, APP_CULLED spawns, no-parent-world parts, unresolvable templates, unknown enum/mode fallbacks) without any env gate; per-part detail stays behind the existing trace envs
  - extra-data keys classify as Unknown instead of the Metadata catch-all when the registry has no entry; the corpus census lists every Unknown key and the gate fails on a new one
  - the NIF audit reports block reachability per corpus (referenced from a root vs orphan blocks) and the generated audit shows both numbers
  - field-level documented losses (documented_fields) appear as counts in the audit summary, not only as per-block records
  - no behaviour change beyond reporting; captures and digests match the pre-task state
  - tools/verify is green
---

# NIF-P11.2 Runtime visibility for skips, fallbacks and orphan blocks

## Context

The block audit is healthy: 116 types, all typed, 0 opaque blocks and
0 failures in both gate corpora, 93 apply-full. The remaining silent places
are not parse failures but quiet runtime decisions:

- `scene_build` skips are env-gated. LOD skips, `APP_CULLED` parts spawned
  hidden and `no parent world` parts are correct behaviour, but without
  `NIF_TRACE_SKIP_PARTS` nothing reports them. A scene that loses parts looks
  identical to a scene that never had them.
- `nif_extras::classify_key` falls through to `Metadata` for every key the
  registry does not know. 712 keys currently sit in that class. A genuinely
  new key from another corpus would land there silently.
- The audit counts block types present in a file, not whether a root
  references them. Orphan blocks parse and count, but are never applied.
- Field-level losses are recorded per block through `documented_fields`, but
  the summary does not surface how often they occur.

This is a small visibility task, in the same spirit as the shader census in
`SHADER-009`: make the quiet places countable, then hold the line with the
gate. No behaviour changes.

## Scope

- Add always-on counters to the scene build: LOD skip, `APP_CULLED` spawn,
  no-parent-world skip, unresolvable mesh template fallback, unknown
  enum/mode fallback. Print one summary line with the startup trace; keep
  per-part lines behind the existing env gates.
- Change `classify_key` so an unregistered key is `Unknown`, not `Metadata`.
  Regenerate `docs/generated/NIF_EXTRAS.md`; every currently observed key
  gets its measured class or an explicit `Unknown` with a reason. The gate
  fails on a new `Unknown` key in the gate corpora.
- Extend `tools/nifaudit` with reachability: for each corpus, count blocks
  referenced from the root graph vs orphan blocks. Show both numbers in the
  generated audit.
- Surface `documented_fields` totals in the audit summary (per field name,
  per corpus), so field-level loss is a number, not a footnote.
- Add a guard test: a deliberately unknown extra key classifies as `Unknown`
  and a deliberately orphan block is counted.

## Data

- `crates/fiesta-runtime/src/scene_build.rs`: skip sites and counters.
- `crates/fiesta-runtime/src/nif_extras.rs`: `classify_key` registry.
- `crates/fiesta-nif/src/file.rs`: `documented_fields` per type.
- `tools/nifaudit`: reachability walk and audit generation.
- `docs/generated/NIF_EXTRAS.md` and `NIF_TRANSLATION_AUDIT.md`: outputs.

## Rules

- Reporting only. No skip, fallback or classification behaviour changes
  beyond `Metadata` â†’ `Unknown` for unregistered keys.
- Counts are deterministic per file/corpus and safe to assert in tests.
- The per-part trace stays env-gated; only the summary is always on.

## Out of scope

- Closing the apply-partial types themselves. It is `NIF-P11.3`.
- New block parsing or manifest stage changes.
- Gameplay consumers for text keys or other currently unwired data.

## Observable step

A headless run prints one line such as
`scene skips: lod=3 culled=12 no-parent=0 template-fallback=1` for the
account background and for Rou. The audit shows referenced vs orphan counts
per corpus and the documented-field totals. A new unknown extra key in a
fixture fails the census check.

## Progress (2026-12-10)

- `scene_build::SceneBuildCounters` now counts LOD skips, authored-hidden
  spawns that start culled, and parts without a parent world. The counters
  travel on `ScenePlan`.
- The menu `BackgroundPlan` carries the counters; `apply_inner` always prints
  `scene skips: lod=... culled=... no-parent=... template-fallback=...
  unknown-mode=...` when it builds the scene camera. Per-part detail remains
  behind `NIF_TRACE_SKIP_PARTS`.
- `ParticlePlan::template_fallbacks` counts mesh-template references that did
  not resolve to geometry and feeds the summary.
- `ExtraClass::Unknown` is the fallback for unregistered keys. The
  `extras_report` census now emits `unknown` rows, runs in `tools/verify`, and
  the committed `docs/generated/NIF_EXTRAS.md` makes a new key a gate diff.
- `nifaudit` now parses with `parse_with_audit` and reports documented-field
  totals per corpus and per field in `NIF_TRANSLATION_AUDIT.md`.
- `fiesta-nif::refs` walks every authored reference, including refs nested in
  `AvObject`, `DynamicEffect`, `ControllerSequence` and
  `BoneLodController`. `nifaudit` reports reachable vs orphan blocks per
  corpus, rootless files and orphan types. Measured: COMPACT 1,243,166
  reachable / 6 orphan, LEGACY 1,212,858 / 5, 0 rootless files. Guard tests
  pin an orphan fixture and a rootless file.
- The map path now aggregates `SceneBuildCounters` per unique NIF and prints
  the same always-on `scene skips:` line as the menu path.
- The task is ready for the gate.

## Acceptance

- Skip/fallback summary is always printed; no env needed.
- Unknown extra keys are typed, listed and gate-checked.
- Reachability and documented-field totals are in the generated audit.
- No visual or digest change; `tools/verify` is green.

