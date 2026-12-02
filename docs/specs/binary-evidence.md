# Binary evidence: values to extract from Fiesta.bin and the server executables

Stand: 2026-12-02. Feasibility probe done (see §1.2), extraction **not started**.
This is the work list for upgrading marked fallbacks and unverified units to
`ValueSource::Measured` values with recorded evidence.

Nothing in `reference/` sanctions or documents binary analysis; this file is
the decision record for it. Scope of the decision: read-only static analysis
of the shipped client/server binaries we already use as the corpus, for
interoperability evidence. No patching, no re-distribution, no code copying —
values and formulas only, re-implemented clean-room against measurements.

## 0. Rules (from `docs/specs/F2.md`)

1. **Gap-fill and verify, never shadow.** If a value exists in an SHN table,
   the table stays the source of truth. The binary either confirms it or
   reveals the conversion factor; it never becomes a competing value.
2. **Every extracted value lands typed.** `ValueSource::Measured { evidence }`
   in `fiesta-links`, or it stays a marked `Fallback` with its stable ID.
3. **Evidence record per value:** binary name + SHA256, virtual offset,
   string/RTTI anchor, disassembly or data snippet, and one runtime
   observation that confirms it. No bare constants.
4. **Resolving a fallback updates `docs/specs/F2.md`** (U-table) in the same
   change.

## 1. Sources (verified 2026-12-02)

### 1.1 Binaries

| File | Size | SHA256 | PE facts |
|---|---:|---|---|
| `COMPACT\Client\ressystem\Fiesta.bin` | 3,837,952 | `52A26DFB…C9B361018` | x86, base 0x400000, built 2008-12-09, 5 sections |
| `COMPACT\Server\w00_Zone00\5ZoneServer2.exe` | 5,828,608 | `A18129FD…7F628B3C` | x86, base 0x400000, built 2016-06-02, 5 sections |
| `COMPACT\Server\Character\Character.exe` | 927,744 | `28896405…41C5A9E1C` | x86 |
| `COMPACT\Server\w00_Character\Character Release.exe` | 981,504 | `BB897646…43F274CC` | x86 |
| `COMPACT\Server\Login\Login.exe` | 205,824 | `15132FE9…FE1CCF99` | x86 |

Full hashes are recorded here so every evidence entry can reference the exact
binary. Recompute with `Get-FileHash -Algorithm SHA256` before citing.

**Version skew caveat:** the client binary is from 2008, the zone server from
2016, and the corpus SHN is the 20.x generation (`tools/verify` reports
`10.2.0.0=6, 20.0.0.4=70`). Formulas read from the 2016 server may postdate
the 2008 client. Every formula needs a runtime observation against our own
simulator before it counts as confirmed.

### 1.2 Probe verdict (why this is feasible)

Both binaries are **unpacked PEs with readable strings**:

- `Fiesta.bin`: 12,063 strings (≥5 chars, ASCII+UTF-16). `.text` entropy 6.63
  = normal compiled code. Window class names (`MainMenuWin` at 0x33C1F0),
  full asset path templates, `font.ini`, and Gamebryo RTTI (`NiCamera`,
  `NiScreenSpaceCamera`) are all present.
- `5ZoneServer2.exe`: 19,549 strings. C++ **RTTI method names** survive —
  these are ready-made xref targets (see W3).

Probe scripts (temporary, to be promoted to `tools/research/`):
`bin_probe.py` (PE facts + pattern strings), `bin_ui_scan.py` (window/file
catalog). Offsets below are **file offsets** as printed by the probe; convert
to virtual addresses via the section table before disassembling.

### 1.3 Data tables in the corpus (consumed by these binaries)

| Table | Path | Size | Feeds |
|---|---|---:|---|
| `ActiveSkill.shn` | `Client\ressystem` + `Server\9Data\Shine` | 1,883,771 | W3 |
| `ActiveSkillInfoServer.shn` | `Server\9Data\Shine` | 224,396 | W3 |
| `ActiveSkillGroup.shn` | both | 81,902 | W3 |
| `MobInfoServer.shn` | `Server\9Data\Shine` | 489,178 | W3 |
| `MobRegen` / `MobSetting` | `Server\9Data\Shine` (dirs) | — | W3 |
| `MobRegenAni.shn` | `Server\9Data\Shine` | 1,035 | W5 |
| `MapViewInfo.shn` / `MapInfo.shn` | client `ressystem` | — | W6/W7 |
| `ItemInfo.shn`, `ItemViewInfo.shn`, `WeaponAttrib.shn`, `UpgradeInfo.shn`, `SetItem*.shn`, `GradeItemOption.shn`, `Produce.shn`, `Gather.shn` | client `ressystem` | — | W8 |
| `TextData.shn` / `TextData2.shn`, `NpcDialogData.shn`, `QuestData.shn`, `QuestDialog.shn` | client `ressystem` | — | W10 |
| `BadNameFilter.shn`, `SlanderFilter.shn`, `EmotionFilter.shn` | client `ressystem` | — | W10 |

### 1.4 Repo locations holding today's fallbacks (the targets)

| What | Where | Current value |
|---|---|---|
| `UNITS_PER_METRE` | `game/src/main.rs:2749` | 45.5 |
| `CHARACTER_SCALE` | `game/src/main.rs:2752` | 1.66 |
| `PLAYER_HEIGHT` / `PLAYER_RADIUS` | `game/src/main.rs:2756-2757` | 1.70 / 0.35 × UPM |
| `STEP_HEIGHT` | `game/src/main.rs:2761` | 35.0 |
| `LAYER_TOLERANCE` | `game/src/main.rs:2762` | 60.0 |
| `WALK_SPEED` | `game/src/main.rs:2765` | 170.0 |
| `INPUT_OFFSET` (U7) | `game/src/login.rs:23` | (389.5, 244.5) |
| `SERVER_OFFSET` (U7) | `game/src/login.rs:27` | (166.5, 131.0) |
| U1–U12 registry | `docs/specs/F2.md:230-241` | — |
| Tutorial units | `docs/specs/F4-tutorial.md` §4 | angles=degrees, `cGetCurTime`=ms |

## 2. Work items

### W1. UI placement and layout — resolves U7 (and U3/U4)

**Status: extraction done for the account screen; the rest stays open.**
The window rectangles are *not* passed as literals at creation. Every window
is created with a zero offset in the client's own window space; position and
fit are applied by the framework. The account screen was reduced to the three
NIFs the binary actually loads.

- **Targets:** X/Y/W/H for all windows (priority: `MainMenuWin`, HUD
  (`Game\MainGauge`, `Game\Menu`, `Game\TargetWin`), `NPCDialogWin`,
  `InventoryWin`, `QuestWin`); the resolution fit/anchor rule
  (`UiFitUnproven`); blink ramp timings (U3); tooltip/hit-test offsets.
- **Source:** `Fiesta.bin`.
- **Done (evidence):**
  - xref map for all **115 window identifiers**:
    `docs/generated/UI_WINDOW_XREFS.md` (generated by
    `tools/research/ui_xrefs.py`; 11 names referenced more than once, 103
    once, `EndDialog` unreferenced).
  - creation chain resolved: `0x58F630` (wrapper) → `0x58C910` → `0x58D410`
    (applies name, screen size and the two int arguments), 110 call sites.
  - **every window creation passes `(0, 0)`** for the two int arguments
    (`AccountWin`, `InputPanel`, `WorldSelectWin`, `MiniMapWin`,
    `InventoryWin`, …). They are not screen coordinates; the client's window
    space has no per-window literal offset on the account screen.
  - the account framework init (`0x425B60` → `0x425420`) computes the UI
    scale from a client rect and the float constants `0x3F47EF9E`
    (0.78125 = 800/1024) and `0x3F560419` (≈0.836). The UI is authored on a
    1024×768 canvas and scaled to the window.
  - **account screen composition:** the binary contains exactly three
    `\Account\*.nif` literals — `LoginBackground.nif`, `LoginInputPanel.nif`,
    `LoginServerList.nif`. `Option.nif`, `OptionSet.nif`, `Exit.nif` and
    `SpawnAppsButton.nif` are never referenced by the client; they were
    removed from the ported login screen. U7 is now scoped to the two panels
    that remain (`INPUT_OFFSET`, `SERVER_OFFSET`).
- **Still open:** what the client's zero window offset means on screen for
  `InputPanel`/`LoginServerList` (centered vs. anchored). Static analysis
  cannot decide it without the framework's render transform. The dynamic
  check is blocked: the COMPACT client stops at start with
  `STATUS_DLL_NOT_FOUND` (`mss32.dll` is not part of the install; the 2008
  Miles DLL from `Legacy\HK 2008` lets it load, but the client then exits
  cleanly without opening a window — it likely needs a launcher and its
  server arguments).
- **Next steps:**
  1. find the framework's window render transform (vtable slot used by
     `0x58D410`) and read the anchor rule;
  2. or run the original client with a launcher and measure the panel rect;
  3. apply the same extraction to the HUD windows (their creation calls are
     all `(0, 0)` as well — expect a per-window layout table in the game
     framework instead of literals).
- **Deliverables:**
  - [x] string→xref map for all 115 identifiers
  - [ ] rect constants for HUD, NPC dialog, inventory, quest windows
  - [ ] fit rule (centering/clamp) as a formula
  - [x] account screen reduced to the three authored NIFs (U7 scope)
  - [ ] the two remaining U7 constants replaced by `ValueSource::Measured`
  - [x] `F2.md` U7 row updated
- **Acceptance:** U7 fallbacks gone or reduced to windows the binary does not
  place; captures match the extracted rects.


### W2. Units and movement — resolves U1/U2 and the tutorial units

- **Targets:** SHN `WalkSpeed`/`RunSpeed` → world units/second multiplier;
  `UNITS_PER_METRE`/`CHARACTER_SCALE`; `STEP_HEIGHT`/`LAYER_TOLERANCE`;
  gravity/jump; angle convention (degrees vs radians); `cGetCurTime` unit.
- **Source:** `Fiesta.bin` (client movement), `5ZoneServer2.exe` (server-side
  speed authority).
- **Resources already found:** zone server `AmpersandCommand::ac_EditSpeed`
  0x2A6754, `ac_HorseSpeed` 0x2A6064, `&speed` 0x2A7B18, `EditSpeed 10x true`
  0x2A705C (GM speed handling shows the unit in use); client `jump.nif`
  0x34F84C.
- **Method:** anchor search for known SHN values (e.g. a distinctive
  `MobInfoServer` speed number) to find consuming code; check the trig/camera
  code for the π/180 constant; identify the WinAPI wrapped by `cGetCurTime`.
- **Deliverables:**
  - [ ] speed multiplier with evidence
  - [ ] UPM/CHARACTER_SCALE confirmed or corrected (tests in `main.rs:6909`
        region pin the values)
  - [ ] angle and time units resolved in `docs/specs/F4-tutorial.md` §4
  - [ ] `F2.md` U1/U2 rows updated
- **Acceptance:** `MapLinkPoint` click-to-move can move at a proven speed;
  tutorial camera/player moves land where the script says.

### W3. Combat and progression formulas — feeds B1/B3 directly

- **Targets:** damage formula (attack/defense mitigation, level-difference
  modifier, crit rate/damage, hit/avoid); XP award (`MonEXP` + level-diff
  penalty); HP/MP regen rates and ticks; class stat coefficients;
  attack-speed→cooldown conversion; mob aggro/leash/respawn defaults.
- **Source:** **`5ZoneServer2.exe` first** (server is authoritative),
  `Character.exe` for stat allocation.
- **Resources already found (RTTI names = xref targets):**
  - hit/crit: `RulesOfEngagement::roe_HitRate` 0x2CEC70,
    `RulesOfEngagementNormalPY::roe_HitRate` 0x2CF008/0x2CF030,
    `…NormalMA::roe_HitRate` 0x2CF190/0x2CF1B8,
    `roe_CriticalRate` variants (NormalPY 0x2CF138, NormalMA 0x2CF288,
    PhisycalSkill 0x2CF35C, MagicalSkill 0x2CF418)
  - XP: `ShinePlayer::so_GetExperienceFromMob` 0x2A9697,
    `sp_LostExperienceByMobKill` 0x2A9030, `sp_LostExperienceByKilled`
    0x2A9110, `sp_NextSaveExperience` 0x2A8E58
  - damage modifiers: `RangeDamage` 0x2A2578, `HideDamage`, `DamageMinusRate`,
    `DamageDownRate`, `DamageMinusAtk` (likely SHN column names too — good
    anchors)
  - respawn: `ShineMob::so_mob_RegenComplete1/2` 0x2AC1E0/0x2AC214,
    GM `&mobbreed <MobIndex> <MobNumber> <RegenSec> <Family> …` 0x2A5498
  - progression: `&levelup` 0x2A79C4, `cLevelUp` 0x2FF264,
    `sp_StatRemainSend : Too many StatPoint` 0x2F1B58
- **Method:** disassemble from the RTTI-mapped functions; the class split
  (`NormalPY` = physical normal, `NormalMA` = magic normal,
  `PhisycalSkill`/`MagicalSkill`) already reveals the formula family
  structure. Cross-check every constant against SHN columns.
- **Deliverables:**
  - [ ] hit/avoid/crit formulas with constants and level-diff terms
  - [ ] damage formula incl. the `*Rate`/`*Atk` modifier semantics
  - [ ] XP formula incl. `sp_LostExperienceByKilled` (death penalty!)
  - [ ] regen tick + respawn parameter mapping for `MobRegen`
  - [ ] `fiesta-server` gains the formulas as data-driven rules with tests
- **Acceptance:** a Slime kill on Rou reproduces the server's HP loss and XP
  numbers; every formula term traces to binary evidence or an SHN column.

### W4. Camera parameters

- **Targets:** FOV, pitch/yaw limits, follow distance min/max, zoom speed,
  camera collision radius, `cMoveCamera` interpolation.
- **Source:** `Fiesta.bin` (client-side only).
- **Resources found:** `NiCamera` 0x35CBC4, `NiScreenSpaceCamera` 0x35EF28,
  `TCI_CAMERASPACEREFLECT`/`TCI_CAMERASPACEPOSITION` 0x36B340/0x36B358
  (Gamebryo is linked in — RTTI helps here too).
- **Method:** xref camera strings to the rig setup; validate against the
  measured tutorial camera moves on Eld.
- **Deliverables:**
  - [ ] camera constant set with evidence
  - [ ] F3 camera rig and tutorial `CameraMove` use proven values
- **Acceptance:** authored camera moves (6480,10445,230,30,350 etc.) render
  the same framing the constants imply.

### W5. Animation and event mapping

- **Targets:** the `event 40103010`-style IDs seen in logs: state→animation
  transition tables, blend times, playback speeds; emotion/dance/sit command
  IDs; hit reaction wiring.
- **Source:** `Fiesta.bin` + `MobRegenAni.shn`.
- **Resources found:** `CriticalHitCtrl.nif` 0x351404,
  `NormalHitCtrl.nif` 0x351420, `CharDamageShake.nif` 0x34F9BC,
  `ActionViewInfo.shn` 0x331BD0, `Game\ActionWin.nif` 0x334670.
- **Deliverables:**
  - [ ] event ID → KF/animation mapping
  - [ ] hit effect/shake wiring for B1 combat feedback
- **Acceptance:** a hit plays the authored hit control NIF and shake.

### W6. Maps and terrain — helps the 145 unported maps

- **Targets:** HTD height scale (heightmap value → world Z), cell size,
  water-plane logic, `MapLinkPoint` teleport handling, fog/draw distance per
  zone type.
- **Source:** `Fiesta.bin`.
- **Resources found:** `%sfield\%s\%s.ini` 0x350CE0 (per-zone ini!),
  `%sfield\%s\EnvSet.nif` 0x350A20 and the `IDfield`/`KDfield`/`MHfield`
  variants 0x350A38–0x350D1C (zone-type families), `TownPortal.shn` 0x331790,
  `MapInfo.shn`/`MapViewInfo.shn` 0x331D38/0x331D10.
- **Deliverables:**
  - [ ] HTD scale + cell size with evidence
  - [ ] per-zone ini fields documented (fog, env, water)
- **Acceptance:** an unported map's terrain samples at the proven scale;
  the tutorial warp on Rou no longer lands in water without explanation.

### W7. Audio — resolves U5/U6/U12

- **Targets:** `MapViewInfo.BGMVol` scale (0–100 → linear/dB), `BGMDlyTime`
  unit, `AmbienceSound` zone shape + volume scale, `eSoundType` semantics,
  max simultaneous sounds.
- **Source:** `Fiesta.bin`.
- **Resources found:** `%s\AmbienceSound\%s.shn` 0x3519F4,
  `DamageSoundInfo.shn` 0x331A24, `MapViewInfo.shn`.
- **Deliverables:**
  - [ ] volume/delay unit conversions with evidence
  - [ ] `F2.md` U5/U6/U12 rows updated (U12 stays open where the binary is
        silent — thresholds/playlist behavior)
- **Acceptance:** `fiesta-audio` reads the fields with proven units.

### W8. Items and equipment — feeds B2

- **Targets:** the `_One` weapon-family → animation-set mapping (U8),
  equipment slot/stat-requirement checks, durability/upgrade constants.
- **Source:** `Fiesta.bin` + item SHN (§1.3).
- **Resources found:** `WeaponAttrib.shn` 0x331AD4, `UpgradeInfo.shn`
  0x331C00, `SetItem*.shn`, `GradeItemOption.shn` 0x3318D8,
  `%sUpgradeTexEff%02u.nif` 0x34FAE8, `Game\ItemUpgrade.nif` 0x33ABD4.
- **Deliverables:**
  - [ ] `_One` mapping extracted (resolves U8)
  - [ ] slot/requirement rules documented for B2
- **Acceptance:** a `_One` weapon selects the same animation family the
  client does.

### W9. Asset resolution — resolves U9

- **Targets:** search-path order for `ResChar\`, `ResMap\`, `ResMenu\` and the
  fallback rules (what the client tries when a file is missing).
- **Source:** `Fiesta.bin`.
- **Resources found:** `ResChar\` 0x32E6A0, `ResMap\` 0x32E6D0, `ResMenu\`
  0x32E6D8, and the full path template set (Appendix B).
- **Deliverables:**
  - [ ] ordered search-path table with evidence (settles
        `FallbackReason::AssetRootPrecedence`)
  - [ ] `F2.md` U9 row updated
- **Acceptance:** `sanctuary`/`horse`/`elderinground`/`DECOR` resolution order
  is no longer a guess.

### W10. Strings, fonts and rules

- **Targets:** `FontSet.FS_Size` unit px/pt (U4) — settle at the
  `CreateFontA` call site; character name validation (charset/length); UI
  message strings not in resources; default key bindings.
- **Source:** `Fiesta.bin` + filter SHN.
- **Resources found:** `font.ini` 0x32E758, `shinefontfileencrypt` 0x32E6E4
  (font files are encrypted — name of the decrypt routine is in the binary),
  imports `CreateFontA` 0x396A7A / `CreateFontIndirectA` 0x3965050 /
  `AddFontResourceA` / `RemoveFontResourceA`, `BadNameFilter.shn` 0x32EB50,
  `SlanderFilter.shn` 0x32EB28, `TextData.shn`/`TextData2.shn`,
  `DefaultInputRemapping.ini` 0x33B490, `KeyRemappingWin` 0x33B544.
- **Deliverables:**
  - [ ] font size unit resolved (`FontIniUnproven` → Measured or documented)
  - [ ] name validation rules for the character-creation slice
  - [ ] default key map extracted
- **Acceptance:** typed login text and character names behave like the client.

### W11. Network opcodes — deferred

- **Targets:** packet IDs/struct layouts.
- **Decision:** only worth doing if we ever go packet-level. `fiesta-server`
  is a rule crate, not a network emulator. **Do not start** without a new
  decision in `docs/PLAN.md`.

## 3. Cross-cutting tasks

- [ ] Promote the temp probes to `tools/research/bin_strings.py` and
      `bin_pe.py` (and resolve the stale `tools/research/__pycache__/` question)
- [ ] Optional: Ghidra headless or `capstone`-based xref helper for
      string→function mapping
- [ ] Evidence record template (binary+SHA256, VA offset, anchor, snippet,
      runtime observation, resulting `ValueSource`) in `docs/specs/F2.md`
- [ ] Regression pins: tests asserting the shipped constants equal the
      extracted values, so a corpus swap (different client build) fails loudly
- [ ] Per work item: update the U-table in `docs/specs/F2.md` when a fallback
      resolves

## 4. Priority

1. **W1 UI placement** — resolves U7 and unblocks the whole F4 UI roadmap
   (HUD, NPC dialog, inventory, quests)
2. **W2 Units** — quick wins; unblocks click-to-move and closes the tutorial
   unit questions
3. **W3 Combat/XP** — the B1 spine ("Slime jagen auf Rou") needs it
4. **W4 Camera + W5 Animation** — combat feel and the authored camera
5. **W6 Maps + W7 Audio** — batch work for the map port
6. **W8 Items** — ahead of B2
7. **W9/W10** — as their slices approach
8. **W11** — deferred by decision

## 5. Out of scope

- No code copying from the binaries; formulas are re-implemented clean-room
  against evidence.
- No patching, no running the original client/server as part of `tools/verify`.
- Nothing shadows an SHN value (rule 0.1).
- No calibrated constants: unproven values stay visible `Fallback`s.

## Appendix A — UI window catalog (115 identifiers in `Fiesta.bin`)

Exact names as extracted (spelling including the client's typos):

Account/login (5): `AccountWin`, `InputPanel`, `TextPanel`, `WorldSelectWin`,
`EndDialog`.

Character (10): `CharCreateWin`, `CharCreateOkCancelWin`,
`CharCreateViewCtrlWin`, `CharSelectMenuWin`, `CharInfoWin`, `CharTitleWin`,
`StatTitleWin`, `HairShopWin`, `HairShopViewCtrlWin`, `CHairShopOkCancelWin`.

HUD core (19): `MainMenuWin`, `HP_Panel`, `SP_Panel`, `StatusWin`,
`TargetWin`, `MiniMapWin`, `FullMapWin`, `WorldMapWin`, `WingStoneMapWin`,
`MoneyWin`, `ActionWin`, `AnnounceWin`, `SpeechBubbleWin`,
`SysMsgDisplayWin`, `SystemWin`, `HelpWin`, `CalculatorWin`, `RoarWin`,
`PrisonTimeWin`.

Chat/social (8): `ChatDisplayWin`, `ChatCommandPanel`, `FriendWin`,
`FriendAddWin`, `FriendCallWin`, `PartyMemberWin`, `UserTradeWin`,
`PrivateStoreWin`.

Bars/icons (14): `SlideBar`, `BaGdOptBar`, `EfSdOptBar`, `EnEfOptBar`,
`ToSdOptBar`, `ChrShadowBar`, `LongGroundBar`, `LongObjectBar`, `SelectIcon`,
`Title1Icon`, `Title2Icon`, `Title3Icon`, `Title4Icon`, `Fill_Skill_Panel`.

Skills (3): `SkillWin`, `SkillPowerWin`, `NPCSkillWin`.

Items/shop (15): `InventoryWin`, `ChargedItemWin`, `ChargedItemInvenWin`,
`CompensationInvWin`, `ItemMallMenuWin`, `ItemShopWin`, `ItemUpgradeWin`,
`ShopWin`, `NPCItemWin`, `NPCSoulWin`, `MiniHouseInventoryWin`, `StorageWin`,
`ProductionWin`, `ProductSelectWin`, `ProductInitWin`.

Quests (16): `QuestWin`, `QuestNewsWin`, `QuestFinishWin`, `KingdomQuestWin`,
`KQuestTimeWin`, `RewardWin`, `NPCDialogWin`, `HolyPromisWin`,
`HolyPromiseAddWin`, `PkKqRankingWin`, `PkRealTiemRankWin`, `WeaponTitleWin`,
`WeaponTitleDeleteWin`, `WingStoneWin`, `GoddessWingWin`, `RidePetWin`.

Shortcuts (6): `ShortCutHorizontalWin`, `ShortCutHorizontalSubWin`,
`ShortCutVerticalWin`, `ShortCutVerticalSubWin`, `KeyRemappingWin`,
`PgEditWin`.

Guild (13): `GuildAcademyWin`, `GuildAcademyMenuWin`,
`GuildAcademyNoticeEditorWin`, `GuildCombatPropensityChangeWin`,
`GuildCreateWin`, `GuildListWin`, `GuildMasterMenuWin`, `GuildMenuWin`,
`GuildNameChangeWin`, `GuildNoticeEditorWin`, `GuildNpcMenuWin`,
`GuildWarInformWin`, `GuildWarStateWin`.

Wedding (4): `WeddingInfoWin`, `WeddingProposeInputWin`,
`WeddingProposeOutputWin`, `WeddingProposeResultWin`.

GM/system (2): `GMCommandWin`, `OptionBaseWin`.

Footnotes: `ChatDisplayWin2` (0x33636C) and `LoginOver` (0x3323C4, a state
name) exist as strings but fall outside the 115-name extraction pattern
(names ending in a digit / not a window suffix). `CastingBar` exists only as
the asset path `Game\CastingBar.nif`, not as a standalone identifier.

## Appendix B — authored file references in `Fiesta.bin` (243, grouped)

UI NIFs (client `resmenu\` roots): `Account\LoginBackground.nif`,
`Account\LoginInputPanel.nif`, `Account\LoginServerList.nif`;
`CharSelect\selectBack.nif`, `CharSelect\SelectPanel.nif`,
`CharSelect\CharacterGlowall.nif`, `CharSelect\fairy.nif`;
`CharCreate\CreatBack.nif`, `CharCreate\CreatPanel.nif`,
`CharCreate\CreatCharInfo.nif`, `CharCreate\CreatCharTurnButton.nif`;
`shop\HairShopBack.nif`, `shop\HairShopWin.nif`, `shop\ShopPanel.nif`;
`Common\MessageWin.nif`, `Misc\CharSelectMark.nif`,
`Misc\MoveTargetPoint.nif` (click-to-move marker!), `loading\NowLoading.TGA`,
`loading\ProgressBar.tga`, `Game\*.nif` (≈95 HUD windows — the full `Game\`
prefix set: `MainGauge`, `Menu`, `Menu01`, `Menu_Particle`, `TargetWin`,
`Minimap`, `QuickSlot`, `QuestWin`, `DialogBtn`, `NPCFace`, `CastingBar`,
…).

Combat/feel: `CriticalHitCtrl.nif`, `NormalHitCtrl.nif`,
`CharDamageShake.nif`, `Number.nif`, `DESTROY.nif`, `FAIL_0.nif`, `FAIL_1.nif`,
`SUCC_1.nif`, `SUCC_2.nif`, `OX_O.nif`, `OX_X.nif`, `jump.nif`,
`%sGetQuest.nif`, `%sIngQuest.nif`, `%sFinQuest.nif`, `NewQuestEffect.nif`.

Maps: `%sfield\%s\%s.ini`, `%sfield\%s\EnvSet.nif` (+ `IDfield`/`KDfield`/
`MHfield` variants), `%sminimap\%s.dds`, `%sLoading\%s.tga`,
`TownPortal.shn`, `WorldMapAvatarInfo.shn`.

Characters: `%s%s-m\set%03d.nif`, `%s%s-m\Face%03d.nif`, `%s%s-m\%s-m.kfm`
(and `-f`), `%sHDetail\%s.tga`, `charcreate\Effects\Effect_*_[fm].nif`.

SHN tables referenced: `AbState`, `AbStateView`, `ActionViewInfo`,
`ActiveSkill`, `ActiveSkillView`, `BadNameFilter`, `CharacterTitleData`,
`ChargedEffect`, `ClassName`, `ColorInfo`, `DamageSoundInfo`, `EmotionFilter`,
`FaceInfo`, `Gather`, `GradeItemOption`, `HairColorInfo`, `HairInfo`,
`ItemInfo`, `ItemShopView`, `ItemViewInfo`, `KingdomQuestDesc`, `MapInfo`,
`MapViewInfo`, `MiniHouse`, `MobInfo`, `MobViewInfo`, `NpcDialogData`,
`NPCViewInfo`, `PassiveSkill`, `PassiveSkillView`, `Produce`, `ProduceView`,
`QuestData`, `QuestDialog`, `RaceNameInfo`, `Riding`, `SetItem`,
`SetItemEffect`, `SetItemView`, `SlanderFilter`, `SubAbState`, `TextData`,
`TextData2`, `TownPortal`, `UpgradeInfo`, `WeaponAttrib`, `WeaponTitleData`,
`WorldMapAvatarInfo`, `%s\AmbienceSound\%s.shn`.

Config: `font.ini`, `shinefontfileencrypt` (font cipher name),
`DefaultInputRemapping.ini`.
