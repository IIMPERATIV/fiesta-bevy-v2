---
id: RESEARCH-BINARY-EVIDENCE
title: Binary evidence work list
category: research
status: active
---
# Binary evidence: values to extract from Fiesta.bin and the server executables

Stand: 2026-12-09. Feasibility probe done (see §1.2). W1-2008 is done and
parked; W1-2015, W12a and the W12 audit items are done. This
is the work list for upgrading marked fallbacks and unverified units to
`ValueSource::Measured` values with recorded evidence.

Nothing in the research notes sanctions binary analysis by itself; this file
is the decision record for it. Scope of the decision: read-only static analysis
of the shipped client/server binaries we already use as the corpus, for
interoperability evidence. No patching, no re-distribution, no code copying —
values and formulas only, re-implemented clean-room against measurements.

## 0. Rules (from `docs/tasks/project/Done/F2-authored-link-layer.md`)

1. **Gap-fill and verify, never shadow.** If a value exists in an SHN table,
   the table stays the source of truth. The binary either confirms it or
   reveals the conversion factor; it never becomes a competing value.
2. **Every extracted value lands typed.** `ValueSource::Measured { evidence }`
   in `fiesta-links`, or it stays a marked `Fallback` with its stable ID.
3. **Evidence record per value:** binary name + SHA256, virtual offset,
   string/RTTI anchor, disassembly or data snippet, and one runtime
   observation that confirms it. No bare constants. **Values from different
   client profiles never mix** — every record names the binary it came from.
4. **Resolving a fallback updates `docs/tasks/project/Done/F2-authored-link-layer.md`** (U-table) in the same
   change.
5. **Note everything.** Every extracted item (value, name, rule, path) lands
   in a generated inventory or the evidence tables. Nothing is dropped
   silently — the same accounting discipline as the block audits.

## 1. Sources (verified 2026-12-02)

### 1.1 Binaries

| File | Size | SHA256 | PE facts | Role |
|---|---:|---|---|---|
| `Legacy\Fiesta Online 2015\Fiesta Online DE\Fiesta.bin` | 7,123,456 | `0E6BC55E8AE4145BACA49F61888EE4D4FF8CF33DF5E92035DB8FC9950DB7DA3A` | x86, built 2015-04-06 | **primary client evidence** (matches the corpus UI generation) |
| `COMPACT\Client\ressystem\Fiesta.bin` | 3,837,952 | `52A26DFB6E27FCD42960438871D35F2A7EB6E4783EC8D28A5020226C9B361018` | x86, built 2008-12-09 | parked profile **UI 2008** (W1-2008 results) |
| `Legacy\Shine Online 2005\Shine.bin` | 3,121,152 | `C82B368F2B46A283B40AF9294781EDE1A73780BBF99ABD630A33B5AB9E41FEC4` | x86, built 2005-06-30 | future profile **UI 2005-era** (Shine Online predecessor) |
| `COMPACT\Server\w00_Zone00\5ZoneServer2.exe` | 5,828,608 | `A18129FD83D214DF49F7F7D44B65E5A4226E29DE37C8B3B80BCAFF8B7F628B3C` | x86, base 0x400000, built 2016-06-02, 5 sections | server rules (W3) |
| `COMPACT\Server\Character\Character.exe` | 927,744 | `2889640536A271468EF17CC6C74BD6F8799222E3BD95B81D53EA59D41C5A9E1C` | x86 | character rules (W3) |
| `COMPACT\Server\w00_Character\Character Release.exe` | 981,504 | `BB8976464B2E0AE8513C677543F274CC253C27D1FE6323C787E1CE52B27D3F4E` | x86 | character rules (W3) |
| `COMPACT\Server\Login\Login.exe` | 205,824 | `15132FE91F76B61BEFF877F0A80725A909FAB4923CD9C7E9DA76FE87FE1CCF99` | x86 | account rules (W10) |

Full hashes are recorded here so every evidence entry can reference the exact
binary. Recompute with `Get-FileHash -Algorithm SHA256` before citing.

### 1.1a Client profile decision (2026-12-02)

The corpus matches the **2015** client generation, not the 2008 one. Proof:
the 2015 binary references `\Account\Exit.nif` and
`\Account\SpawnAppsButton.nif` (part of its account screen) while the 2008
binary does not; it carries **260 window identifiers** vs 115, **116 measured `c*`
Lua host API names** vs 0 exposed as strings, and 210 shader strings vs 127.

Consequences, decided together with the user:

- **Primary evidence source = the 2015 binary.** W1-2015 re-runs the UI
  extraction there and corrects the account screen (the panels removed in
  commit `9348c05` come back as 2015-profile panels).
- **The 2008 W1 work is parked, not deleted**: it becomes profile
  **UI 2008** (`docs/generated/UI_WINDOW_XREFS.md`, the W1-2008 findings).
  Nothing about it is thrown away.
- **UI version switch later:** a `ui-version` profile key (`auto` = corpus
  match = 2015; `2008`; later `2005`) is the groundwork of this slice; the
  in-game switch is its own later slice.
- **Profile 3 = `Shine Online 2005\Shine.bin`** (built 2005-06-30) as the
  early-era UI, analyzed when the switch slice starts.

Engine-level semantics are profile-stable: the `Ni*` type registry is
287 (2008) vs 288 (2015) classes. Game-level surface (UI, `c*` API, loading
screens) is not — it must be extracted per profile.

**Version skew caveat (server side):** the zone server is from 2016 and the
corpus SHN is the 20.x generation (`tools/verify` reports
`10.2.0.0=6, 20.0.0.4=70`). Formulas read from the 2016 server may postdate
the clients. Every formula needs a runtime observation against our own
simulator before it counts as confirmed.

### 1.2 Probe verdict (why this is feasible)

All three client binaries are **unpacked PEs with readable strings**:

- `Fiesta.bin` 2015: 46,441 strings (>=5 chars), **260 window identifiers**,
  **288 `Ni*` runtime class names**, 210 shader strings, 116 measured `c*` API names.
- `Fiesta.bin` 2008: 12,063 strings, 115 window identifiers, 287 `Ni*`
  classes. `.text` entropy 6.63 = normal compiled code. Window class names
  (`MainMenuWin` at 0x33C1F0), full asset path templates, `font.ini`, and
  Gamebryo RTTI (`NiCamera`, `NiScreenSpaceCamera`) are all present.
- `5ZoneServer2.exe`: 19,549 strings. C++ **RTTI method names** survive —
  these are ready-made xref targets (see W3).

Probe scripts (temporary, to be promoted to `tools/research/`):
`bin_probe.py` (PE facts + pattern strings), `bin_ui_scan.py` (window/file
catalog), `ui_xrefs.py` (already in `tools/research/`, --bin aware).
Offsets below are **file offsets** as printed by the probe; convert to
virtual addresses via the section table before disassembling.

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
| U1–U12 registry | `docs/tasks/project/Done/F2-authored-link-layer.md:230-241` | — |
| Tutorial units | `docs/tasks/game/Done/F4-tutorial.md` §4 | angles=degrees, `cGetCurTime`=ms |

## 2. Work items

### W1. UI placement and layout — resolves U7 (and U3/U4)

Split into **W1-2008** (done, parked as profile UI 2008) and **W1-2015**
(done; the primary source per §1.1a). Shared finding from W1-2008: the
window rectangles are *not* passed as literals at creation — every window is
created with a zero offset in the client's own window space, and position and
fit are applied by the framework.

#### W1-2008 (done, parked — profile UI 2008)

- **Source:** `COMPACT\Client\ressystem\Fiesta.bin` (2008, `52A26DFB…`).
- **Done (evidence):**
  - xref map for all **115 window identifiers**:
    `docs/generated/UI_WINDOW_XREFS.md` (generated by
    `tools/research/ui_xrefs.py`; 11 names referenced more than once, 103
    once, `EndDialog` unreferenced).
  - creation chain resolved: `0x58F630` (wrapper) → `0x58C910` → `0x58D410`
    (applies name, screen size and the two int arguments), 110 call sites.
  - **every window creation passes `(0, 0)`** for the two int arguments
    (`AccountWin`, `InputPanel`, `WorldSelectWin`, `MiniMapWin`,
    `InventoryWin`, …). They are not screen coordinates.
  - the account framework init (`0x425B60` → `0x425420`) computes the UI
    scale from a client rect and the float constants `0x3F47EF9E`
    (0.78125 = 800/1024) and `0x3F560419` (≈0.836). The UI is authored on a
    1024×768 canvas and scaled to the window.
  - **account screen composition (2008):** exactly three `\Account\*.nif`
    literals — `LoginBackground.nif`, `LoginInputPanel.nif`,
    `LoginServerList.nif`. The 2008 client never loads `Option.nif`,
    `OptionSet.nif`, `Exit.nif`, `SpawnAppsButton.nif`.
- **Dynamic check blocked (documented):** the COMPACT client stops at start
  with `STATUS_DLL_NOT_FOUND` (`mss32.dll` is not shipped); with the 2008
  Miles DLL from `Legacy\HK 2008` it loads but exits cleanly without a
  window — it likely needs a launcher and its server arguments.
- **Parked state in the repo:** commit `9348c05` reduced the ported account
  screen to the 2008 composition. W1-2015 restores the 2015 panels (see
  below); that commit is *not* reverted, it is the UI 2008 profile state.

#### W1-2015 (done — primary source)

- **Source:** `Legacy\Fiesta Online 2015\Fiesta Online DE\Fiesta.bin`
  (2015, `0E6BC55E…`).
- **Done (evidence):**
  - xref map for all **260 window identifiers**:
    `docs/generated/UI_WINDOW_XREFS-2015.md` (259 referenced once,
    `EndDialog` unreferenced).
  - **account composition:** `\Account\LoginInputPanel.nif`,
    `\Account\LoginServerList.nif`, `\Account\Exit.nif`,
    `\Account\SpawnAppsButton.nif`, `\Account\SpawnAppsNotice.nif`.
    No `Option.nif`, no `OptionSet.nif`, no `LogIn.nif` (the 2015 release
    does not ship `LogIn.nif` at all). Window names: `InputPanel`,
    `AccountWin`, `WorldSelectWin`, `WorldSelectExitWin`, `SpawnAppsWin`.
  - creation chain: `0x893D10` → `0x896BE0` → `0x895110`; the wrapper maps
    to the same property setters as 2008 (`+0xac`, `+0xb0`, `+0x98`,
    `+0x9c`, `+0x8c`, `+0x12c`), re-confirming the framework shape.
  - **correction of the 2008 reading:** the two int arguments are **child
    indices** (`+0xac` indexes the child array `+0xb4`), not positions.
    The zero-offset observation was never a position claim.
  - **measured placement (account panel):** the running 2015 client at
    1024x768 puts `LoginInputPanel` at **(731.5, 435.5)**, derived from the
    `ID`/`Password` field centres (client pixels (775..931, 485..509) and
    (775..931, 564..588); NIF rects 46..194 x 53..70 and 46..194 x 132..149;
    79 px spacing = 1:1). Byte scan finds **no** 731.5/435.5 or centering
    literals in the binary — the layout is **computed at runtime** by the
    game framework (anchor rule), not stored in the engine, a NIF or a
    layout file. This answers "where is it stored": in the client's layout
    code, not in data.
  - `SpawnAppsWin` is loaded by the account framework but **not visible** on
    the authored account screen (verified against the running client); it
    stays loaded and is gated behind `MENU_LOGIN_SPAWN_APPS=1`.
  - `WorldSelectExitWin` (`Exit.nif`) belongs to the world-select screen;
    offline the world select is unreachable, so its placement stays a marked
    U7 fallback. `Account_SvList_US.tga` is missing from every install; the
    `Account_SvList.tga` base texture carries the dialog art at the same UVs
    (`TEXTURE_LOCALE_VARIANT`).
- **Dynamic check unblocked for the account screen:** the full 2015 install
  ships its own `Mss32.dll`/`d3dx9_25.dll` and runs; loading screen and
  account screen were captured at 1024x768. Beyond the account screen it
  needs a login server (user-confirmed: login is not possible offline).
- **Deliverables:**
  - [x] `docs/generated/UI_WINDOW_XREFS-2015.md` (260 identifiers)
  - [x] account composition table for the 2015 profile
  - [x] `Exit` + `SpawnAppsButton` restored as 2015-profile panels;
        `Option`/`OptionSet` rejected on evidence
  - [x] account panel measured; server/exit stay marked fallbacks
  - [x] docs/tasks/project/Done/F2-authored-link-layer.md U7 rows per profile
  - [x] captures regenerate; full gate
- **Acceptance:** the ported account screen matches the 2015 composition;
  every placement value is either measured with evidence or a marked
  fallback; nothing from profile 2008 is lost.

#### UI version switch (groundwork in this slice, switch later)

- [x] `ui-version` profile key exists: `MENU_UI_PROFILE` (`auto` = corpus
      match = 2015; `2008` selects the parked composition; `2005` =
      `Shine.bin` when that slice starts)
- [x] evidence records and generated tables carry the profile/binary identity
- [ ] the in-game UI switch itself stays a later slice (decision noted in
      `docs/PLAN.md`)

- **Open across both profiles:** server-list, exit-dialog and spawn-apps
  placement. The account panel is measured for 2015; the others stay marked
  U7 fallbacks (the world select needs a login server to observe).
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
  - [ ] angle and time units resolved in `docs/tasks/game/Done/F4-tutorial.md` §4
  - [ ] docs/tasks/project/Done/F2-authored-link-layer.md U1/U2 rows updated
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
  - [ ] docs/tasks/project/Done/F2-authored-link-layer.md U5/U6/U12 rows updated (U12 stays open where the binary is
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
  - [ ] docs/tasks/project/Done/F2-authored-link-layer.md U9 row updated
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

### W12. Engine runtime semantics — Ni registry, shaders, camera effects, loading screens

The client binaries ship their own Gamebryo runtime, which contains the
**interpretation rules** for everything the NIFs carry: which block types the
engine understands, how controllers/interpolators animate, what shader names
and render states mean, how cameras and lights behave, how loading screens
are selected. Decided with the user: extract as much as possible and **note
all of it** (rule 0.5).

**Scope guard:** the NIF **data** (camera parameters, light colors, sizes) is
authored in the files and already read by `fiesta-nif`. The binary supplies
*names, rules and defaults* only — it never becomes a second data source.

**Probe results (2015 binary, read-only scan 2026-12-02):**

- **288 `Ni*` runtime class names** (2008: 287; `NiTexture` the only 2015
  addition) — the engine's type registry: `NiCamera`, `NiLookAtController`,
  `NiLightColorController`, `NiLightDimmerController`,
  `NiControllerSequence`/`NiControllerManager`, `NiTextKeyExtraData`,
  `NiGeomMorpherController`, `NiFlipController`, `NiPathController`, …
- **210 shader strings** (2008: 127): `shader\` library loading,
  `LoadAndRegisterShaderLibrary`, `MaskShader`, `MaskShader_NoAlphaBlend`,
  `Shader Loading Error`, `renderstate_entry_*`, `TCI_*` texture-space modes.
- **25 camera strings:** `cCameraEffect`, `cGetCameraCtrl`, `cSetCameraCtrl`,
  `cResetCamera`, `cMoveCamera`, `CameraShake` (plus UI states
  `CameraShakeNor`, `CameraShaketClick`).
- **59 light/fog strings:** `fogon`, `fogoff`, `LightAmb*` UI states.
- **loading screens:** `%sLoading\%s.tga`, `%sLoading\%s.png`,
  `Common\Loading`, `loading\NowLoading.TGA`, `loading\ProgressBar.tga`,
  `loading\NowLoadingTextColor.tga`, `LoadingFrameWork`.
- **116 measured `c*` Lua host API names** (2008 exposes none as strings):
  `cBlinkMainMenu`, `cBlinkEffect`, `cBlinkInven`, `cBlinkItemShop`,
  `cBlinkQuestAccept`, `cBlinkShortCut`, `cBlinkSkill`, `cActChar`,
  `cActSkill`, `cAddSysMsg`, `cAckMainStep`, … — the complete script-host
  surface, including the `cBlink*` HUD effects deferred in S4.

Sub-items:

- **W12a — Ni registry inventory (cheap, do first).** Generate
  `docs/generated/NI_RUNTIME_REGISTRY.md`: every `Ni*` class listed and
  classified against `fiesta-nif` the same way block audits work —
  parsed / rendered / evaluated / documented, no silent gaps. This is the
  "note all of those" deliverable in the project's own accounting style.
  **Done:** `tools/research/ni_registry.py` → 288 names (2015) / 287 (2008),
  113 parser types (110 handled, 3 opaque), 175 engine-only; `NiTexture` is
  the only 2015-only class; every parser type exists in the 2015 registry.
- **W12b — camera effects.** `cCameraEffect`, `CameraShake`,
  `cSetCameraCtrl` semantics; merges with the W4 camera targets.
- **W12c — lighting and fog semantics.** Light color/dimmer controller
  behavior, `fogon`/`fogoff` defaults, ambient handling.
- **W12d — shader semantics.** Shader library loading and registration,
  `MaskShader` variants, render-state and texture-stage parameter names
  (`renderstate_entry_*`, `TCI_*`); feeds the Bevy renderer's fidelity.
- **W12e — loading screens.** Per-zone path rules (`%sLoading\%s.tga/.png`),
  progress bar and tip behavior; feeds W6 map porting.
- **W12f - `c*` host API map.** All names listed with host status in
  `docs/research/lua-host-api.md` (98 typed + 18 binary-only); upgrades the
  S4 98-call classification and unblocks the `cBlink*` HUD effects.
- **W12g — UI cross-link** (W1: the 260 identifiers).
- **W12h — audio cross-link** (W7: `ResSound\`, `DamageSoundInfo`).

- **Method:** string/xref extraction first (the inventories), then
  disassembly per area. Every item gets an evidence record with binary
  identity (rule 0.3); nothing counts as confirmed without one runtime
  observation.
- **Deliverables:**
  - [x] W12a `NI_RUNTIME_REGISTRY.md` (all classes accounted for)
  - [x] W12f the c* host API map (116 names: 98 typed + 18 binary-only; `docs/research/lua-host-api.md`)
  - [x] W12d shader/render-state inventory (`docs/formats/shader-library.md`)
  - [x] W12b/c camera-effect and lighting/fog rule notes (`docs/research/camera-light-fog.md`)
  - [x] W12e loading-screen path rules (`docs/research/startup-loading.md` section 5)
  - [ ] renderer/script-bridge changes cite the W12 item they came from
- **Acceptance:** inventories cover every extracted item; no semantics
  claimed without an evidence record; the accounting sums (no silent gaps).

## 3. Cross-cutting tasks

- [x] Research tools in `tools/research/`: `ui_xrefs.py` (window xref map,
      `--bin` aware) and `ni_registry.py` (Ni registry inventory).
- [x] Promote the remaining temp probes to `tools/research/binprobe.py`
      (strings, RTTI, import call sites). The stale `__pycache__/` question
      is closed by the tools inventory in `tools/README.md`.
- [x] `capstone`-based xref helper for string-to-function mapping:
      `binprobe.py --xrefs` (see `font_xrefs.py` for the font-API special
      case).
- [x] Evidence record template (binary+SHA256 **and UI profile**, VA offset,
      anchor, snippet, runtime observation, resulting `ValueSource`) in
      section 3.1 below. Per work item, update the U-table in
      `docs/tasks/project/Done/F2-authored-link-layer.md` when a fallback
      resolves.
- [ ] Regression pins: tests asserting the shipped constants equal the
      extracted values, so a corpus swap (different client build) fails loudly
- [x] Generated inventories (`UI_WINDOW_XREFS*.md`, `NI_RUNTIME_REGISTRY.md`)
      are committed alongside the tools

### 3.1 Evidence record template

Copy this block into the owning task or research note for every measured
value extracted from a client binary. No bare constants.

```markdown
- **Value:** <what it is, with unit>
- **Binary:** <name> (profile: COMPACT 2008 / 2015 DE / ...),
  sha256: `<hex>`, size: <bytes>
- **Anchor:** VA `0x…` (file offset `0x…`), section `<name>`,
  string/RTTI: `<anchor>`
- **Snippet:** <short disassembly or data excerpt, own words>
- **Runtime observation:** <capture, trace line or test name that confirms it>
- **Result:** `ValueSource::Measured` in `<crate>::<const>`
  (or the stable `FallbackReason` while unproven)
```

Rules: recompute the SHA256 before citing it; values from different client
profiles never mix; a value without a runtime observation stays a marked
fallback, not `Measured`.

## 4. Priority (execution order)

1. **[done 2026-12-02] W1-2015 + W12a** — account screen corrected to the
   corpus UI (`Exit`/`SpawnApps` restored, account panel measured, `Option`/
   `OptionSet` rejected), Ni registry inventory generated, `MENU_UI_PROFILE`
   groundwork landed.
2. **W12f (`c*` API map) + W12d (shader semantics)** — the script bridge and
   the renderer are the biggest beneficiaries. (Next.)
3. **W2 Units** — quick wins; unblocks click-to-move and closes the tutorial
   unit questions.
4. **W3 Combat/XP** — the B1 spine ("Slime jagen auf Rou") needs it.
5. **W4 Camera + W5 Animation** (with W12b) — combat feel and the authored
   camera.
6. **W6 Maps + W7 Audio** (with W12e) — batch work for the map port.
7. **W8 Items** — ahead of B2.
8. **W9/W10** — as their slices approach.
9. **W11** — deferred by decision.
10. **UI version switch (in-game) + profile 2005 (`Shine.bin`)** — later
    slice, by user decision.

## 5. Out of scope

- No code copying from the binaries; formulas are re-implemented clean-room
  against evidence.
- No patching, no running the original client/server as part of `tools/verify`.
- Nothing shadows an SHN value (rule 0.1).
- No calibrated constants: unproven values stay visible `Fallback`s.

## Appendix A — UI window catalog (115 identifiers in `Fiesta.bin`, profile UI 2008)

The 2015 profile catalog (260 identifiers) arrives with W1-2015 as
`docs/generated/UI_WINDOW_XREFS-2015.md`. Exact names as extracted
(spelling including the client's typos):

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

## Appendix B — authored file references in `Fiesta.bin` (243, grouped, profile UI 2008)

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
