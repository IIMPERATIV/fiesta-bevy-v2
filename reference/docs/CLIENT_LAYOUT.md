# Client layout and references

Stand: 2026-11-26

This is the folder map of the reference client. Asset roots are never
committed, see `docs/DECISIONS.md` for the resolving rules.

## Client root

```
C:\Users\Fuchs\Downloads\Fiesta\COMPACT\Client
```

Since 2026-11-26 this is the canonical root: a merge of every client and
server version into one "newest file wins" tree, 34.994 files / 5,4 GB. The
matching `COMPACT\Server` holds 1.806 files / 462 MB. The old `Full Client`,
`Fiesta NA 2016` and `Fusion Data Editor v21.0.0` trees were removed when
COMPACT was built; `maps/manifest.ini` now points at COMPACT. The TW2008
client survives under `%USERPROFILE%\Downloads\GitHub - TW2008 Base Client
10212022`. See `docs/DECISIONS.md` 0027 and 0054.

Archive: `C:\Users\Fuchs\Downloads\Fiesta\Legacy\HK 2008`, the original 2008
release (12.334 files). Same NIF version mix as COMPACT, just a much smaller
snapshot. Useful as a reference for original behaviour, not as an asset
source. `Legacy\Hunter Kingdom Files` is a second, smaller archive.

## Top-level folders

| Folder | Content |
|---|---|
| `LuaScript` | unknown, not investigated yet |
| `miles` | unknown, likely the Miles audio middleware |
| `reschar` | everything the game treats as a "character": player/class models, monsters, NPCs, animations (`.nif`, `.kf`, `.kfm`). Also class-specific armour. `set*.nif` are swappable outfits (torso/arms, legs/hips, feet, head); `set200.nif` is the base body when nothing is equipped, `set001.nif` the Joker/Sentinel base (`D0058`). The `.kfm` manifests map Fiesta event codes to `.kf` animations and are parsed since `D0059`. This is the M2 corpus, not just `Fighter-m`. |
| `resctrl` | NIF sprite numbers for floating combat text: damage, `Miss`, `Crit`, positioned above the attacked monster |
| `reseffect` | skill and character effects for players and monsters, occasionally animated HUD elements |
| `resitem` | class weapons and armour, cash-shop costumes, housing/furniture items |
| `resmap` | map assets: SHMD, INI/HTD, SHBD, NIF props, sky, water, ground. Already covered by M3. |
| `resmenu` | HUD, menus, cursors, loading screens, item icons, everything UI |
| `ressound` | map ambience, music, character sound effects, UI sounds, all audio |
| `shader` | Fiesta shader sources |
| `Skin` | possibly custom HUD backgrounds, unverified |

Map portal gates and similar interactive objects are also handled as
`reschar` entities. The mapping is decoded: `MobInfo.shn.InxName` is the
`reschar` folder name, `MobViewInfo.shn.FileName` is the model key, and
`NPCViewInfo.shn` carries the NPC equipment slots. The SHN format is fully
documented in `docs/SHN_FORMAT.md`, implemented in `crates/fiesta-shn`
(`shndump` CLI), and can also be read with
`SHN EDITOR\Fusion Data Editor.exe` (21.0.0). Client tables live in
`Client\ressystem`, server tables in `Server\9Data\Shine`.
See also `docs/M2_RESEARCH.md`.

## External reference

`https://fiesta-wiki.com/` is the primary game-data reference (NA version).

Covered: quests, items (weapons, shields, gears, jewels, bracelets,
talismans, mini pets, skins, mounts, premium items), skills and set effects,
alchemy, titles, cards, lucky capsule, licenses, and a mob database
(4908 entries, split into general and hero mobs). The six classes with their
promotion paths are Fighter, Cleric, Archer, Mage, Trickster, Crusader.

Limitation: mob detail pages carry stats, level, HP/XP, location and related
quests, but **no model filenames**. The asset mapping (`reschar` model <->
mob/NPC/gate id) comes from the SHN tables. The wiki and the SHN are
complementary, not interchangeable.

## Open

- `LuaScript`, `miles`, `Skin`: content unverified.
- SHN tables are decoded on paper (`docs/SHN_FORMAT.md`), the Rust reader
  (`fiesta-shn`) is M5 work.
- `reseffect` particle systems are parsed but not rendered.
- `resctrl` combat text and `resmenu` HUD are not started.
