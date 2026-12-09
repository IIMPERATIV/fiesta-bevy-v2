---
id: ARCH-CONTENT-PROFILES
title: Content profile and asset ID contract
category: architecture
status: active
---
# Content profiles and asset IDs

This is the contract for selecting a local Fiesta installation and resolving
authored assets from it. It exists so menus, maps, loading screens and audio do
not grow private path rules and so a later content-profile switch is a data
change, not a rewrite.

The port does not ship game assets. Every profile points at an installation the
user already owns.

## 1. Terms

- **Content profile**: one coherent selection of local installation roots plus
  version and locale metadata.
- **Active profile**: the profile used for the current run.
- **Asset domain**: a category with its own root order, such as menu, loading,
  maps, audio, fonts, scripts or shn.
- **Asset ID**: a stable logical name for an authored asset. It is not a path.
- **Root**: a local directory that contains the authored tree.
- **Fingerprint**: optional known file names or hashes used to validate a root,
  not to guess by folder name.

## 2. ContentProfile

A profile has these fields:

| Field | Meaning |
|---|---|
| `id` | Stable lowercase ASCII slug, `[a-z0-9._-]`. Never a path. |
| `label` | User-facing name, for example `COMPACT (DE)`. |
| `version_hint` | Detected or user-provided version label. Informational. |
| `locale` | UI/text locale such as `de` or `en`. |
| `roots` | Ordered client roots. The first root that resolves an asset wins. |
| `server_root` | Optional server tree for SHN and server rules. |
| `domains` | Optional per-domain root override. Missing entries use `roots`. |
| `fingerprint` | Optional validation markers from the installation. |
| `schema_version` | Profile/settings schema version. |

A profile is identified by `id`. Paths are data; they are never used as the
profile identity.

### Example settings file

The reference schema uses TOML. Placeholder paths are intentional; the
repository never contains a real installation path.

```toml
schema_version = 1
active_profile = "compact-de"

[[profiles]]
id = "compact-de"
label = "COMPACT (DE)"
version_hint = "COMPACT / 2015 DE"
locale = "de"
roots = ["<install>/COMPACT/Client"]
server_root = "<install>/COMPACT/Server"

[profiles.domains]
# Optional. Omitted domains use roots.
audio = ["<install>/COMPACT/Client"]
```

## 3. Local settings

Settings live outside the repository. The default locations are:

| Platform | Path |
|---|---|
| Windows | `%APPDATA%\fiesta-in-rust\settings.toml` |
| macOS | `~/Library/Application Support/fiesta-in-rust/settings.toml` |
| Linux | `$XDG_CONFIG_HOME/fiesta-in-rust/settings.toml`, else `~/.config/fiesta-in-rust/settings.toml` |

Precedence for the settings file itself:

1. `--settings <path>`
2. `FIESTA_SETTINGS`
3. platform default above

The file contains paths, profile metadata and fingerprints only. It never
contains game assets, and no absolute installation path is committed to the
repository. The repository may ship a schema example with placeholders.

`maps/manifest.ini` remains a local developer convenience for map work. It is
not the public profile store and may be absent in a clean clone.

## 4. Root and profile precedence

For the active run:

1. `--client <dir>` (and `--server <dir>` where the tool supports it)
2. `FIESTA_CLIENT` / `FIESTA_SERVER`
3. the active profile in the settings file
4. no root: fail with an error that names the accepted `--client` and
   `FIESTA_CLIENT` inputs

An explicit CLI or environment root wins for that run and does not rewrite the
stored profile. An invalid root fails; there is no silent fallback to a guessed
sibling directory.

## 5. Asset domains

| Domain | Owns | Root source |
|---|---|---|
| `menu` | login, account, character select/create/preview, HUD panels | active profile |
| `loading` | loading screens and their textures | active profile |
| `maps` | SHMD, SHBD, terrain, scene NIFs, map-local audio | active profile, optionally per map |
| `audio` | BGM, UI and world audio | active profile |
| `fonts` | font files and font INI | active profile |
| `scripts` | Lua chunks and script data | active profile |
| `shn` | client and server data tables | active profile, server root when needed |

A domain resolves through its own ordered roots. A domain override is a full
root list, not a single replacement path.

## 6. Asset IDs

An asset ID is a dot-separated lowercase ASCII name. It carries no extension,
no version name and no absolute path.

```text
menu.account.background
menu.account.panel.login
menu.account.decor
menu.loading.eld
map.eld.shmd
map.eld.scene
audio.bgm.title
font.ui.default
script.tutorial
shn.chr_basic_equip
```

Rules:

- The namespace owner defines and documents the ID. `menu.*` belongs to the
  menu registry; `map.*` to the map layer; `audio.*` to audio; and so on.
- IDs are stable. Renaming one is a schema change and needs a migration or a
  compatibility alias.
- The menu uses an enum/newtype (`MenuAssetId`) so a missing ID is a compile
  error where possible. Cross-domain IDs remain typed strings at the boundary.
- The registry maps IDs to relative paths. No other menu module builds a
  `resmenu/...` path.
- A save or settings file may store an ID; it must not store a resolved
  absolute path as the identity.

## 7. Resolution and errors

Resolve one asset ID like this:

1. Pick the domain root list from the active profile.
2. For each root in order, resolve the relative path using the existing
   `AssetRoot` rules:
   - exact spelling first
   - then case-insensitive component matching
   - caller-declared extension fallbacks in the caller's order
3. The first hit wins. The result records the root that supplied it.
4. If no root supplies the file, return a typed error that names the asset ID,
   domain and every root that was tried.

Missing assets are errors, not blank textures or silent substitutions. A
visual fallback is allowed only when a later task introduces a stable
`FallbackReason` for it and documents the user-visible consequence.

Root precedence that overrides an authored path remains a
`ValueSource::Fallback` with `FallbackReason::AssetRootPrecedence`. It is not an
authored link.

## 8. Coherent profiles and mixing

**Coherent** is the default and the supported mode: one installation supplies
all domains. A coherent profile is the only mode that can be assumed correct
without a compatibility test.

**Mixed** means per-domain roots from different installations. It is
experimental:

- It requires a compatibility check for the affected domains.
- The UI must mark the profile as experimental.
- A save records the profile id and the domain overrides.
- The port never silently falls back from a mixed profile to a coherent one.

The likely safe mixes (for example maps from one client and UI from another)
still need evidence. They are not part of the first release contract.

### Core profile for this port (2026-12-09)

This port uses **COMPACT 2008** as the coherent core installation. That client
was built 2008-12-16 and ships the complete data set in one place: client
files (`resmenu`, `resmap`, `reschar`, …), the **server files**, and the full
SHN table set (256 client + 220 server).

| Tier | Installation | Rule |
|---|---|---|
| **Core (required)** | COMPACT 2008 | Every user supplies this. It is the reference for implementation and verification. |
| **Optional (extended)** | Fiesta 2015 DE, Shine 2005/2006, Bright Kingdom 2006, Moe Promise | Never required. Additional content if the user has the install. |

The driver is the SHN/server basis: **2015 DE is client-only** (no server
files, 182 SHN tables versus COMPACT's 476). Pairing a 2015 client with
COMPACT SHN would be a mixed profile and needs a schema-compatibility check
(the 2008 and 2015 SHN schemas may differ). Until such a check exists, the
coherent COMPACT profile is the supported core. 2015 is a modern-client
reference for later graphic work; the legacy installs are optional content
expansion.

## 9. Saves and profiles

A save or character record stores the `profile_id` and a content fingerprint.
On load:

- same profile and same fingerprint: load normally
- same profile, different fingerprint: warn about changed files
- different profile: warn and require confirmation; do not silently substitute
  assets or map IDs

The menu-only build has no character save yet. The rule is recorded now so the
first save format does not bake in a path.

## 10. Legal rule

- The user supplies every installation. The port does not download, copy or
  redistribute game assets.
- A profile stores paths, labels and fingerprints only.
- The repository contains code and schema examples with placeholders, never a
  real installation path or a game file.
- No profile feature may require a specific store, account or patch level.

## 11. Current code seams

| Seam | Today | Contract role |
|---|---|---|
| `ClientRoots` in `game/src/menu/mod.rs` | one `Vec<PathBuf>` from `--client` | becomes the active profile's ordered roots |
| `AssetRoot` in `crates/fiesta-links/src/root.rs` | case-insensitive resolution, extension fallback, root precedence | one-root resolver used per profile root |
| `maps/manifest.ini` and `fiesta-map::manifest` | local map roots and logical map entries | developer map manifest, not the public profile store |
| `game/src/main.rs` | `--client`, `FIESTA_CLIENT` | adds `--settings`, `FIESTA_SETTINGS` and profile precedence |
| `game/src/menu/asset()` | builds `resmenu/account/<file>` directly | replaced by the menu registry in `UI-009` |

## 12. First implementation tasks

- `UI-009` logical menu asset IDs: the `MenuAssetId`/`MenuAssetMap` registry and
  the account-screen refactor. It must land before UI-003, UI-005, UI-006 and
  UI-007 add more screens.
- `GAME-003` install root and local settings: first-run root, validation,
  precedence and the settings file. It depends on `UI-009`.

Later tasks extend the same contract to loading screens, maps, audio, fonts,
scripts and SHN. They do not invent a second path mechanism.

## 13. Out of scope

- The settings screen, profile switcher or live switching.
- Downloading, patching or bundling game data.
- Per-domain mixing UI.
- Changing NIF, SHN or map semantics.
- A save format; this document only defines the profile identity it must carry.
