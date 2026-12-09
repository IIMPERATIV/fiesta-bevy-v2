---
id: SHN-005
title: Skill and combat data
category: game
status: todo
priority: p3
depends_on: [SHN-001]
evidence:
  - crates/fiesta-shn/src/lib.rs
  - crates/fiesta-shn/src/values.rs
  - crates/fiesta-links/src/action.rs
  - crates/fiesta-server/src/ai.rs
  - docs/formats/shn.md
  - docs/tasks/game/ToDo/GAME-009-combat-and-xp.md
acceptance:
  - one client `ActiveSkill` row resolves the authored cost, range, cast/delay, damage, target and class columns for the one `GAME-009` action
  - the 19 nameless `I32` cells in `ActiveSkill` are addressed by a documented index map with a test, or reported as a typed column gap; they are never silently skipped
  - `ActionViewInfo` remaining columns, `ActiveSkillView`, `ActiveSkillGroup`, `ActionEffectInfo`, `ActionEffectItem`, `ActionRangeFactor`, `MultiHitType`, `WeaponAttrib` and `MobWeapon` have typed readers for the chosen action or return a typed `NoCombatAction` result
  - `ActiveSkillInfoServer` supplies the server hit/damage values for the same action; the client and server copies of `ActiveSkill` stay separate
  - `GAME-009` executes one authored action through this surface; no damage formula, cooldown, range or mob HP value is invented
  - no parser change; `game/` contains no `Block::`, no `fiesta_nif::parse` and no `parse_kfm`
  - cargo test, cargo run -p taskboard -- --check and tools/verify are green
---

# SHN-005 Skill and combat data

## Context

`SHN-001` found `ActiveSkill` (2,791 rows, 96 columns), `ActiveSkillView`
(32 columns), `ActiveSkillInfoServer` (19 columns), `ActiveSkillGroup`
(2 columns), `ActionEffectInfo` (7 columns), `ActionEffectItem` (3 columns),
`ActionRangeFactor` (8 columns), `MultiHitType` (7 columns), `WeaponAttrib`
(6 columns) and `MobWeapon` (22 columns) without a consumer. `ActionViewInfo`
has 10 columns; `fiesta-links::action` reads 4.

`ActiveSkill` carries 19 nameless `I32` cells inside the `nIMPT`/`nT0..nT3`
block. A named lookup cannot address them; an index map or a typed gap is
required.

## Scope

- Resolve one `ActiveSkill` row by `InxName`.
- Resolve the action codes from `ActionViewInfo`.
- Resolve the visual/animation fields from `ActiveSkillView`.
- Resolve the server hit/damage values from `ActiveSkillInfoServer`.
- Resolve `ActionRangeFactor`, `MultiHitType`, `WeaponAttrib` and
  `MobWeapon` for the chosen action.
- Document or address the 19 nameless `ActiveSkill` cells.

## Rules

- Do not invent a damage formula, a cooldown, a range or a mob HP value. Use
  the authored column; an unproven conversion is a marked fallback.
- The first slice uses one authored action. Skill trees, combos, passive
  skills, status effects and full VFX stay out of scope (`SHN-001` section 8).
- The client and server copies of `ActiveSkill` are separate. The client copy
  feeds the client action; `ActiveSkillInfoServer` feeds the server values.
- Do not build the HUD or combat text. `UI-001` owns the HUD.
- Do not execute the server AI.

## Observable step

A headless trace selects one authored `ActiveSkill` and one `ActionViewInfo`
row, prints the cost, range, cast/delay, damage, target, class and action
codes, and hands the typed action to `GAME-009`. The nameless columns are
either printed through the index map or reported as a typed gap.

## Acceptance

- One authored action resolves all required values.
- The nameless column block is handled explicitly.
- Client and server skill tables stay separate.
- Missing data is loud.
- No parser change and the layering guard is green.
- `tools/verify` is green.
