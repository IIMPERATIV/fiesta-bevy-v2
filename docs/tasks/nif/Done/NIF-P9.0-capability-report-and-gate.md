---
id: NIF-P9.0
title: NIF capability report and coverage gate
category: nif
status: done
priority: p2
depends_on: []
evidence:
  - crates/fiesta-nif/src/manifest.rs
  - crates/fiesta-nif/src/capability.rs
  - tools/nifdump/src/main.rs
  - tools/nifaudit/src/main.rs
  - docs/generated/NIF_TRANSLATION_AUDIT.md
  - crates/fiesta-runtime/src/scene_build.rs
  - crates/fiesta-nif/src/blocks.rs
acceptance:
  - every loaded NIF yields a capability report per block type and field: full, partial, none or unknown, with a stable reason
  - the report is generic: no block index, asset path or node name branch exists in fiesta-runtime or game
  - nifaudit and the gate consume the report and fail when a used type is none or unknown without a documented exception
  - a new NIF using known types loads with zero code changes; an unknown type is a typed gap, not a panic
  - tests cover a full, a partial and an unknown synthetic NIF; tools/verify is green
---

# NIF-P9.0 NIF capability report and coverage gate

## Context

The NIF audit is corpus-level: 113 used block types, currently 90 full,
23 partial and 2 none. It does not tell a running scene which handlers applied
to the NIF it just loaded. That is why a missing block type is found only after
someone inspects a file and reports a visual bug.

The target is a **capability report** produced from the same typed blocks the
runtime already has. A NIF load asks: which block types and fields are present,
which handlers exist, and what is missing? The result is data, not a per-file
repair.

The report must be block-type-driven. Block indices are stable only inside one
file, and many particle systems have an empty node name (`NiParticleSystem ''`),
so neither index nor name is a valid dispatch key.

## Scope

- Define a runtime capability report:
  - NIF path and Gamebryo version
  - used block types and counts
  - per-type status: `full`, `partial`, `none`, `unknown`
  - for partial/none: the missing fields and a stable reason
  - total counts by status
- Reuse `tools/nifaudit/src/specs.rs` as the stage authority or move the
  authority into a shared crate; do not create a second status table.
- Expose the report to `nifdump` (for one NIF) and `nifaudit` (for a corpus).
  A per-file report is the useful debugging surface.
- Add a gate rule:
  - `unknown` fails.
  - `none` fails unless the type is listed in a documented exception table.
  - `partial` is allowed only with a reason and evidence.
- Ensure the runtime path is generic: the report and the scene builder read
  block types and fields, never block indices, asset names or node names.
- Add synthetic tests for a fully covered type, a partial type and an unknown
  block.
- Run the report over both corpora and compare it with the current audit
  totals. A mismatch is a defect.

## Acceptance

- A one-NIF command prints the per-type status and the missing fields.
- A corpus run produces the same totals as the current audit or explains the
  difference.
- An unknown type is a typed `unknown` entry, not a panic or a silent skip.
- A new NIF using only known types loads without code changes.
- `grep` over `fiesta-runtime` and `game/` shows no block-index, asset-path or
  node-name dispatch.
- `tools/verify` is green.

## Out of scope

- Closing the 25 type gaps (P9.1 to P9.8).
- New client corpora (P9.8).
- Visual sign-off.
- Any per-NIF branch.

## Result (2026-12-08)

- The coverage authority moved from `tools/nifaudit/src/specs.rs` into
  `crates/fiesta-nif/src/manifest.rs`. The audit tool and the runtime now
  read the same table; there is no second status table.
- `fiesta_nif::capability::CapabilityReport` reads the serialized header block
  table, so it classifies a file even when a block body is unknown and the
  body parse stops. `CapabilityStatus` is `full` (apply full), `partial`
  (apply partial) or `none` (no applied effect); a type without a manifest
  entry is `unknown`.
- `nifdump --capability <file.nif>` prints the per-type status, the stable
  manifest reason and the parser fields that are decoded but not interpreted;
  it exits non-zero only for an unlisted `none` or an `unknown` type.
- `nifaudit` now runs the same gate over both corpora: `unknown` always
  fails, `none` fails unless it is in the documented exception table
  (`NiSkinPartition`, owned by P9.6). The current corpora pass with that one
  exception.
- Tests in `capability.rs` build minimal 20.0.0.4 headers for a full
  (`NiNode`), a partial (`NiTexturingProperty`), a none (`NiSkinPartition`)
  and an unknown type, and assert both the classification and the gate.
- The report is type-driven only: no block index, asset path or node name is
  read or compared in the report path.
