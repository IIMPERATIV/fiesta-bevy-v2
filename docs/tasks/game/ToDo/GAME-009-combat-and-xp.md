---
id: GAME-009
title: Combat and XP
category: game
status: todo
priority: p3
depends_on: [GAME-006, GAME-007, SHN-001]
evidence:
  - crates/fiesta-shn/src/values.rs
  - crates/fiesta-shn
  - crates/fiesta-links/src/action.rs
  - crates/fiesta-runtime/src/animation.rs
  - crates/fiesta-server/src/ai.rs
  - docs/formats/shn.md
  - docs/PLAN.md
acceptance:
  - one authored mob is placed from the MobInfo/MobViewInfo source named by SHN-001; no mob is hand-placed
  - the player targets the mob and executes one authored attack or skill action; the trace shows the action, hit, damage and death
  - damage and XP use the authored columns named by SHN-001; an unmeasured conversion is a ValueSource fallback with a stable reason, never a hidden constant
  - the XP award crosses the authored first-level threshold and changes the level; no curve is invented
  - a fixed headless combat trace is reproducible; a capture shows the targeted mob and the attack
  - game/ contains no Block::, no fiesta_nif::parse and no parse_kfm
  - cargo test, cargo run -p taskboard -- --check and tools/verify are green
---

# GAME-009 Combat and XP

## Context

Combat was never built. M6.1-M6.5 are open: targeting, combos, damage, skill
VFX and reactions. The data exists in SHN and links: `MobInfo`,
`MobViewInfo`, `ActiveSkill`, `ActionViewInfo`, animation KF/KFM and the
authored action links. The game has no target, no attack, no health and no XP.

This is the first combat slice: one player, one authored mob, one attack,
damage, death and XP. It is not a full combat system.

## Scope

- Spawn one authored mob from the source that `SHN-001` names.
- Add target selection and one authored melee or skill action.
- Resolve damage and death from authored values.
- Award XP and apply the authored first-level threshold.
- Keep the trace deterministic and headless.

## Data

- `fiesta-shn` `MobInfo`, `MobViewInfo`, `ActiveSkill` and the value helpers
  in `fiesta-shn::values`.
- `fiesta-links::action` for `ActionViewInfo` links.
- `fiesta-runtime` animation and scene building for the attack action.
- `fiesta-server::ai` only as data evidence; this task does not execute the
  server AI.

## Rules

- Do not invent a damage formula, an attack range, a cooldown, a mob HP value
  or an XP curve. Use the authored column; if the conversion is not measured,
  carry it as a marked fallback and record the blocker.
- The first slice uses one authored action. Combos, skill trees and full VFX
  are later slices.
- The HUD, floating combat text and target frame are `UI-001`; this task
  proves the state and the trace, not a new HUD.
- Mob AI, aggro and respawn are `GAME-011`. The first combat slice may use a
  stationary authored mob.

## Observable step

A fixed headless run spawns one authored mob, targets it, executes one
authored attack and kills it. The trace names the mob row, the action, the
damage source, the death and the XP award. The XP crosses the authored
first-level threshold and the level changes. A capture shows the mob and the
attack.

## Out of scope

- Full skill trees, combos and reactions.
- Mob AI, pathing, aggro and respawn (`GAME-011`).
- Drops and inventory (`GAME-010`).
- The HUD, combat text and target frame (`UI-001`).
- PvP, parties and instance rules.

## Acceptance

- One authored mob is targetable and killable.
- Damage, death and XP come from authored data or a named fallback.
- The first level-up follows the authored curve.
- The combat trace is deterministic and the capture proves the slice.
- `tools/check_game_layering` and `tools/verify` are green.
