---
id: NIF-P9.6
title: Skin partition
category: nif
status: done
priority: p3
depends_on: [NIF-P9.0]
evidence:
  - crates/fiesta-runtime/src/skin.rs
  - crates/fiesta-runtime/examples/skin_partition_sweep.rs
  - crates/fiesta-runtime/src/scene_build.rs
  - crates/fiesta-nif/src/blocks.rs
  - crates/fiesta-nif/src/capability.rs
  - docs/generated/NIF_TRANSLATION_AUDIT.md
acceptance:
  - NiSkinPartition is either applied or proven equivalent to NiSkinData for the corpus, with a written decision
  - a skinned NIF using a partition is traced against the NiSkinData result; no vertex or weight mismatch remains
  - the audit moves NiSkinPartition from none to full or to a documented reference with a reason
  - no per-character or per-NIF skin override is added
  - tools/verify is green
---

# NIF-P9.6 Skin partition

## Context

`NiSkinPartition` has 20,331 instances and is the largest `apply=none` type.
The parser reads it; the runtime skins from `NiSkinData` bone weights. That
may be correct for the current corpus, but it is not proven.

A partition can split a skin into sub-meshes with per-partition bone palettes
and vertex streams. If a NIF relies on partition-local bone indices, using the
global `NiSkinData` weights can be wrong even when the file parses.

The task must not guess. It either implements the partition path or proves the
equivalence on real NIFs.

## Scope

- Read and compare `NiSkinPartition` and `NiSkinData` for skinned NIFs:
  vertices, weights, bone indices, bone palettes and triangle lists.
- If the data is equivalent, write the proof and mark the type as a documented
  reference/partial with no visual gap.
- If it differs, implement partition-based skinning behind the same
  `SkinPart` boundary.
- Add a trace: NIF, shape, vertex, partition index, bone palette, weight and
  resulting skinned position for both paths.
- Pick real skinned NIFs from characters and effects; no per-asset override.

## Acceptance

- A real skinned NIF with `NiSkinPartition` produces the same result through
  the chosen path.
- The audit no longer reports `none`; it is `full` or a documented reference.
- The trace covers at least one global-palette and one partition-local case.
- No per-character skin override.
- `tools/verify` is green.

## Out of scope

- New skeletal animation semantics.
- Vertex-colour or material state (P9.2/P9.3).
- Mesh compression not present in the corpus.

## Result (2026-12-08)

- Decision: apply the partition path. `build_skin_part_from` builds per-vertex
  influences from `NiSkinPartition` bone palettes and weights; `NiSkinData` is
  the fallback for vertices the partitions do not cover. Duplicated boundary
  vertices take the first covering partition instead of accumulating the same
  influences twice.
- Evidence that the old path was wrong: the partition weights differ from the
  global `NiSkinData` weights on 24,339 of 1,822,413 COMPACT partition
  vertices and 25,410 of 1,808,868 LEGACY vertices.
- Evidence that the new path is complete: `skin_partition_sweep` reports
  0 uncovered vertices and 0 runtime mismatches over 12,001/12,874 partitions
  (COMPACT/LEGACY), 1,772,014/1,752,094 counted partition vertices. Rigid
  partitions (`num_weights_per_vertex == 0`) do not occur in either corpus.
- `partition_coverage` compares the built `SkinPart` influences with the
  authored partition; the EglackMad character test runs it on a real skinned
  NIF. `NIF_TRACE_SKIN` prints the chosen path and the fallback count.
- Audit: `NiSkinPartition` moves from `input`/`none` to `full`; the capability
  gate exception was removed. No per-character or per-NIF skin override.
