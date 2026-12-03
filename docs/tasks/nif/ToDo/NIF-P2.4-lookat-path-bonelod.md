---
id: NIF-P2.4
title: Look-at flags, path banking and bone LOD
category: nif
status: todo
priority: p2
depends_on: [NIF-P2.1]
evidence:
  - docs/generated/NIF_TRANSLATION_AUDIT.md
  - docs/tasks/nif/BACKLOG.md
acceptance:
  - look-at flags are interpreted
  - path follow-axis and banking are applied
  - bone LOD is a runtime choice
  - the three manifests are updated
  - tools/verify is green
---

# NIF-P2.4 Look-at flags, path banking and bone LOD

## Context

Three related gaps: look-at flags are ignored, path banking and follow-axis
are ignored, and bone LOD is parsed for diagnostics but never applied.

## Evidence

- 6 look-at interpolators, all flags `0x0004`.
- 1,242 COMPACT and 1,253 LEGACY path interpolators. Follow-axis 0 is 1,209
  and 1,219; axis 1 is 27 and 28; axis 2 is 6 and 6. Bank direction 1 is
  1,242 and 1,253.
- 665 and 665 bone-LOD controllers with 1,979 LODs and node groups.

## Scope

- Honor the look-at flags instead of applying rail and aim unconditionally.
- Apply path follow-axis rotation and banking, and the authored smoothing.
- Make bone-LOD selection a runtime choice instead of always using the highest
  LOD.
- Keep the current camera sample separate.

## Acceptance

- A look-at fixture covers both flag states.
- A path fixture covers both follow axes and banking.
- A bone-LOD fixture switches to a lower LOD at the authored threshold.
- `NiLookAtInterpolator`, `NiPathInterpolator` and `NiBoneLODController` are
  updated in the manifest.

## Out of scope

Scene LOD nodes and range LOD data. They are NIF-P4.1.
