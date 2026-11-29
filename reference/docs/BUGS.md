# Known bugs

## Head orientation (fixed, D0067, datalink)

The face and hair attachments were flipped 180 degrees around the character's
right axis: the neck pointed up and the face pointed at the back. The old
`post_rotation` guessed local axes and added a 90 degree X tilt, which left
both wrong.

- Root cause: the attachments were bound straight to `Bip01 Head` instead of
  the authored `FaceLink` / `HairLink` nodes in `set200.nif`. Those five links
  carry the exact rotation the workaround tried to guess.
- Fix: `Rigid` stores `link_local`, `rigid_positions` uses
  `worlds[bone] * link_local`. The flip, the tilt and both calibrated lifts
  are gone. No per-asset tuning remains.
- Verified against the original character front and side views supplied by
  Freddy (2026-11-27). `link_front.png` and `link_side.png` show the front
  strand falling into the face and the brows above the eyes.
- Code: `game/src/main.rs`, `attachment_link_locals`, `rigid_positions`,
  `rig_set_texture`, `PreviewOrbit`.
- Notes: `docs/DECISIONS.md` 0067 (supersedes 0066, which superseded 0009).
- Still open: `FaceInfo` FM/FT variant selection and per-character `HairColor`
  tinting. The grey hair is the base texture itself, not a missing link.

## Base sets render every hair style at once (fixed, D0070)

Fixed in 0070: a class preview now resolves one `HairInfo` style and skips
the embedded `#Hair...` nodes. The notes below describe the root cause.



The class sets carry several named hair nodes and render all of them. Visible
in every class and sex, so it is a loader issue, not an asset issue.

- Measured: `set200.nif` has `#Hair004_Bottom_S`, `#Hair016_Bottom_S`,
  `#Hair017_Bottom_S`, `#Hair017_Top_S`, `#Hair026_Acc_S`,
  `#Hair026_Bottom_S`, `#Hair033_Acc_S`, `#Hair035_Bottom_S` and
  `#Hair036_Front/Top/Bottom_S`. Each carries `_00/_01/_02` child nodes, the
  LOD steps of that style.
- The `NiBoneLODController` is not the switch. Its `node_groups` were printed
  with `--debug`: they contain bones and props (`Bip01 Head`, `HairLink`,
  `FaceLink`, `Shield`, `Weapon`, `Haduri01/02/03`), no hair nodes.
- The data link for the choice is `HairInfo`: `acModelName_Front/Bottom/Top`
  name the same node names, `ucIsLink_*` marks the active parts, and `Grade`
  plus the class column select the variant. Not wired yet.
- Fix direction: render only the `_00` child per style node and filter the
  style through `HairInfo`. No guessing and no hand-picked hide list.

### Hair coverage audit (D0069)

`HairInfo` has 136 unique model names. Coverage check per class and sex
against `reschar/Common/M`, `reschar/Common/F`, the class folder and the set
`NiNode` names:

- 118 files live in `Common/M` and `Common/F`, not in the class folders. The
  `_S_` prefix in `HairInfo` is the real file prefix (`_S_Hair004_Top_L.nif`),
  the class folder only ships a subset. A first pass that only looked at the
  class folders reported 77 missing; that was wrong.
- The `_S` bottom/front/top styles are embedded in the base sets instead of
  shipped as files.
- Result: Fighter, Archer, Mage, Joker and Sentinel are 100% covered for both
  sexes (m 95/95, f 101/101). Cleric male is 91/95, the set200 there is
  missing `Hair035_Bottom_S` and `Hair036_Front/Bottom/Top_S`, which every
  other male set has. That is an asset gap, not a loader bug.
- Consequence for the fix: resolve `HairInfo` style names against
  `Common/<M|F>` first, then the class folder, then the set nodes. All three
  are data, no override list needed.

## Map skinned props: fixed by the NiSkinData bone transforms

The horses, animals and `AIRDOLL` mannequins in Eld and Rou rendered sunk,
rotated and spiking. The final root cause was not the geometry offset and not
the placement. It was the inverse bind matrix.

- Fiesta stores the correct inverse bind in `NiSkinData`'s bone list. Gamebryo
  skins with `bone_world * bone_transform`. At bind, that product is a constant
  skin-to-root transform, not identity. For `horse2` the constant is a rotation
  plus roughly `(-21.7, -0.2, +44.4)`, which is exactly the missing height and
  the missing facing.
- The renderer used `bone_world * bind_world^-1 * (geometry_world * root)`
  instead. It forced the bind to identity and threw away the constant rotation
  and offset. That is why only `duck.nif` looked correct: its constant is
  identity. Every other animal rotated each bone around a pivot that was 44 or
  more units away from the real one, which is the 20 metre head stretch.
- Fix: map skinned parts now use the stored `NiSkinData` bone transforms as the
  inverse bind. The manual ground lift is gone; the skin's own bind transform
  puts the feet on the floor and keeps the authored facing.
- Verified across time: `horse2` bounds stay at x `-66..48`, z `-0.1..104` for
  t=0..5. Dog, pig and duck stay in their pose band. Full maps at t=6 keep all
  28 Eld and 27 Rou skinned parts sane, including AIRDOLL, GuildHall, Shop04,
  cat, chicken and horse1_loop.
- Screenshots: `Eld_horse2_databind_t0/t2/t5.png`,
  `Eld_horse2_databind_front_t2.png`, `Eld_dog_databind_t2.png`,
  `Eld_pig_databind_t2.png`, `Eld_duck_databind_t2.png`.
- The character preview still uses the old skeleton bind path, because it is a
  separate code path and was not part of this bug. Notes: `docs/DECISIONS.md`
  0039. Supersedes 0036 and 0038.

## Roumen terrain cuts through the town (open)

The Rou town is rendered with both the HTD terrain mesh and the authored
ground NIF (`rou_ground.nif` plus `rou_ground1/2`). The coarse HTD hills sit
above the ground NIF and cut through roofs, walls, the harbour and the path
railings. The map props are at their authored SHMD positions; the data bind is
not involved. Both `rou` (Matching client) and `rou_normal` (NA2016) show it,
so it is not a client-version mismatch.

- Evidence: `screenshots/m3/Rou_htd_clip.png` (HTD visible),
  `Rou_htd_hidden.png` (HTD hidden, town clean) and
  `Rou_htd_hidden_overview.png` (hills missing without the HTD).
- The HTD is still needed for the surrounding hills. A global offset or a
  global hide is wrong. The fix has to be a cutout or height mask where the
  authored ground NIF covers the town, or an alignment of the HTD to the
  ground NIF.
- The temporary `NO_TERRAIN=1` experiment was reverted. It is not a shipping
  switch, only a diagnostic.
- Code: `game/src/main.rs` (`setup_map`), `crates/fiesta-map/src/lib.rs`
  (`build_terrain`). Notes: `docs/DECISIONS.md` 0040.
- Urg shows the same class: green HTD strips on cliffs and stairs around the
  town. The same cutout/height-mask fix applies, not yet implemented.

## App "crashes" after a while: it was the screenshot guard

`fiesta-game.exe` closed itself after roughly 15 to 20 seconds because the
capture system still had hard defaults: screenshot at frame 900, exit at frame
1080, applied on every run, not only when a capture was asked for. The window
disappearing looked like a crash. Fixed by making both frames `Option<u32>`
with no default; the app now only captures and exits when `--capture-frame` or
`--exit-frame` is passed. `--free` no longer skips the counter, so freefly runs
can also be scripted with an explicit exit frame. Escape still quits.

- Screenshot writes need a few frames between capture and exit; `30/31` is too
  tight, `60/120` works for maps. NIF previews need `400/420`, below that the
  meshes and DDS uploads are not in the render world yet and the PNG is only
  the clear colour (`D0055`).
- If a real crash ever happens, `crash.log` is the file to read first.

## Player actor facing (fixed, M4.4)

The capsule was rotationally symmetric, so nobody noticed that `player_move`
turned the model with the assumption of a -Z front. The real class actor is
not symmetric: the authored front is +Z in Bevy space.

- Measured: `--class Fighter-m --yaw 0` in the preview shows the face
  (`screenshots/m4/facing_yaw0.png`), `--yaw 3.1415927` the back
  (`facing_yawpi.png`). The preview camera at +Z looks at the front.
- Fix: the movement yaw is `atan2(dfx, -dfy)` instead of
  `atan2(-dfx, dfy)`, i.e. it aligns the authored +Z front with the movement
  direction instead of a -Z front. No per-asset rotation, no offset on the
  actor root; the carrier is the asset's own orientation.
- Consequence: at spawn (rotation identity) the actor faces +Z, matching the
  preview. Walking away from the default camera shows its back, as it should.
- Code: `game/src/main.rs` (`player_move`), screenshots
  `screenshots/m4/Rou_actor_*.png`.
- Note: the spawn cells on Rou are hemmed in by SHBD-blocked trees, so the
  headless walk capture plays the walk clip in place. The clip switch and the
  yaw are still exercised (`kfm: 101010 -> 201010: kind=2 blend=0.100s`).
