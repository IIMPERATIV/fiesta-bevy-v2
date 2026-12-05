---
id: AUDIO-005
title: Audio semantics measurement
category: audio
status: todo
priority: p3
depends_on: [AUDIO-001]
evidence:
  - docs/research/binary-evidence.md
  - docs/formats/audio.md
  - docs/tasks/audio/Done/AUDIO-001-runtime-playback-audit.md
acceptance:
  - BGMVol and BGMDlyTime have measured units or stay marked fallbacks
  - loop and restart behavior for BGM, ambience and UI sounds is recorded
  - the UI trigger map and the character/mob effect-name consumer are documented
  - the 3D distance, cone and occlusion rules are measured or stay marked fallbacks
  - every value cites binary, SHA256, anchor and one runtime observation
---

# AUDIO-005 Audio semantics measurement

## Context

The parser and planner layers take authored values verbatim, but four
semantics are still unproven: `BGMVol` scale, `BGMDlyTime` unit, loop/restart
behavior, and the 3D rules. UI trigger mapping and the character/mob effect
name consumer are also not documented. This is research, not playback code.

## Scope

- Measure `BGMVol` (75/90 observed) and `BGMDlyTime` (1000/10000 observed).
- Record loop, restart and cross-fade behavior for BGM, ambience and UI sounds.
- Map the UI sound triggers (`SoundNor`, `SoundOver`, `SoundClick`,
  `interface\*.wav`) and the `Option_Sound.nif` panel.
- Find the consumer of the character/mob action-sound naming convention.
- Measure 3D distance, cone and occlusion behavior from the Miles calls and
  the client code.
- Use the evidence rules in `docs/research/binary-evidence.md`; no code copy.

## Acceptance

- Every measured value has binary name, SHA256, anchor, snippet and one
  runtime observation.
- Unmeasured values stay `Fallback` with their stable reason, not guessed.
- The UI trigger map and the character/mob effect-name consumer are documented.
- The 3D distance, cone and occlusion rules are measured or stay marked
  fallbacks.
- The U-table in `docs/tasks/project/Done/F2-authored-link-layer.md` is updated
  where a fallback is resolved.
- Findings land in `docs/research/` or `docs/generated/`.

## Out of scope

Runtime playback implementation.
