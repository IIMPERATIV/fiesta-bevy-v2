# Client binaries (measured 2026-12-02)

Evidence for F4. All paths are the user's local installs; no files were changed.
The 2015 install had finished writing: `Fiesta.bin` was 7,123,456 bytes with
last-write 2015-04-20 11:53:36 in two checks, `Fiesta.vdt` 8 bytes at 11:53:38.

## The three clients

| | Open Beta 2008 | Moe Promise 2012 | Gamigo DE 2015 |
|---|---|---|---|
| Path | `Legacy\Open Beta\Fiesta Online` | `Legacy\Moe Promise` | `Legacy\Fiesta Gamigo 2015\Fiesta Online DE` |
| `Fiesta.bin` | 3,608,576 | 5,197,824 | 7,123,456 |
| Build date (PE) | 2008-09-03 | 2012-04-02 | 2015-04-06 |
| Linker | 7.10 (MSVC 7.1) | 7.10 (MSVC 7.1) | 10.0 (MSVC 2010) |
| Sections | 5 | 5 | 6 (adds `.reloc`) |
| `.text` | 0x2FA000 | 0x459000 | 0x544200 |
| `.text` entropy | 6.64/8 | 6.57/8 | 6.65/8 |
| `push ebp; mov ebp,esp` prologues | ~5,615 | ~1,118 | ~17,491 |
| DllCharacteristics | 0x0 | 0x0 | 0x8140 (ASLR + DEP + TS-aware) |
| RSDS PDB | `ShMain.pdb`, `{90976AA4-AAEE-DD4A-9A7E-85947A91B388}`, age 3 | `ShMain.pdb`, `{15B33672-4BAD-304F-B756-E6C423F41947}`, age 1 | `Fiesta.pdb`, `{18C1B8B2-2FA0-2749-88CF-3F7B79945C8E}`, age 1 |
| Lua | none seen | 5.1 in `lua5.1.dll`; no local scripts | **5.2.2 static**; 7 local `.script` files |
| Menu data | — | `resmenu` 260 NIF / 306 KF / 209 HTML | same family |

None is packed or obfuscated. The 2015 binary adds `WININET.dll` (HTTP),
`steam_api.dll` and `BugTrap.dll` (crash logging, `BT_InstallSehFilter`). The
last is not an anti-debug measure. All three use the same core imports:
`WS2_32`, `DINPUT8`, `d3dx9_25`, `Mss32`, `dbghelp`, `imagehlp`.

`Fiesta.vdt` is an 8-byte version marker. Values seen: `AD D7 74 D0 74 D0 75 D0`
(2008), `A9 D7 74 D0 74 D0 75 D0` (2012), `A8 D7 74 D0 70 D0 5C D0` (2015).

## Lua in the 2015 client

No external Lua DLL is imported. The binary contains
`$LuaVersion: Lua 5.2.2 ...` and a `package.path` of
`!\lua\?.lua;!\lua\?\init.lua;!\?.lua;!\?\init.lua;.\?.lua`, so Lua 5.2.2 is
linked into `Fiesta.bin`. The seven files in `LuaScript\` all start with
`1B 4C 75 61 52 00 01 04 04 04 08 00 19 93 0D 0A 1A 0A`: standard Lua 5.2.2
precompiled chunks. See `lua-api.md`.

## RTTI names worth keeping (2015 binary)

Decorated names are kept verbatim so they can be searched in Ghidra/x64dbg.

**Camera**

```
.?AVCameraCtrl@@
.?AVCameraEffect@@
.?AVLookAtEffect@@
.?AVPgWinCamera@@
.?AVNiCamera@@
.?AVNiLookAtController@@
.?AVNiLookAtInterpolator@@
.?AVNiScreenSpaceCamera@@
```

**Menus / windows**

```
.?AVMainMenuWin@@
.?AVCharSelectMenuWin@@
.?AVGuildMenuWin@@
.?AVGuildMasterMenuWin@@
.?AVGuildAcademyMenuWin@@
.?AVGuildNpcMenuWin@@
.?AVItemMallMenuWin@@
.?AVMiniHouseMenuWin@@
.?AVRebirthMenuWin@@
.?AVReviveMenuWin@@
.?AVServerMenuWin@@
.?AVPopupMenu@@
.?AVPopupMenuSubMenu@@
.?AVPopupMenuText@@
.?AVPopupMenuTextCheck@@
.?AVPopupMenuWin@@
```

**Script bridge**

```
.?AVLuaScriptMgr@@
.?AVLuaScript@@
.?AVLuaScriptTutorial@@
.?AVLuaScriptNewBie@@
.?AVLuaArgument@@
.?AVLuaArgumentTutorial@@
.?AVLuaArgumentTutorialStep@@
.?AVLuaArgumentNewBie@@
.?AU?$NiTMap@W4eLuaScriptType@LuaScriptMgr@@V?$NiPointer@VLuaScript@@@@@@
```

**Data layer**

```
.?AVEncryptMethodXor@Encrypt@@
.?AVIEncryptMethod@Encrypt@@
.?AVStream@Encrypt@@
.?AVFileStream@Encrypt@@
.?AVZlibUtil@@
```

`PROTO_NC_MENU_SHOPOPENTABLE_CMD` and `MENUITEM` also appear, alongside
`NiTList<MENUITEM *>` and `NiTMap`/`NiTList` from Gamebryo. Menu NIF paths
are plain strings in the binary, for example `\Account\LoginBackground.nif`,
`\Account\LoginServerList.nif`, `charcreate\creatBack.nif`, `Shop\ShopPanel.nif`.

## What lives where

| Concern | Source | Consequence for the port |
|---|---|---|
| Menu geometry, widget hierarchy, texture names, camera node transforms | `resmenu`/`resctrl` NIFs, **Gamebryo File Format 20.0.0.4** | Parse the format; do not reverse the engine to learn node semantics. |
| Menu strings, screen paths | Binary string table + NIFs + `.html` | Searchable anchors, not hidden logic. |
| Tutorial / newbie / AI behavior | Lua 5.2 `.script` (2015), plain `.lua` in `COMPACT\Server` | Decompile or read; gives the state machine vocabulary. |
| Camera math (`LookAtCamera`, `m_pkLookAt`), UI state transitions, shader setup (`NSBImplementation::SetupNiBinaryShader`) | C++ in `Fiesta.bin` | Targeted static analysis + runtime observation; derive behavior, write original Rust. |
| Font/asset encryption | `Encrypt::EncryptMethodXor` + `shinefontfileencrypt` | One small routine; data-layer problem. |
| Skills, items, states | `.shn` tables (e.g. `ActiveSkill.shn` ≈ 1.8 MB) | `fiesta-shn` already parses these. |

## Particle runtime (P3.18)

The 2015 binary carries the `NiPSys*` class factories, vtables and update
functions. The measured addresses, field offsets and formulas are in
[`particle-reference.md`](particle-reference.md#client-binary-semantics-audit-2026-12-06-nif-p318).
The audit confirmed the gravity strength/force-type/decay/turbulence
formulas, the emitter radius-to-sizes write and the mesh-particle
`scale = sizes * radii` update. Pool fill and the sprite quad extent remain
explicitly unproven.

## Caveats

- The PDB files themselves are not in any of these installs. The GUIDs are
  recorded only so a matching symbol file could be recognized later.
- The `.script` files cover tutorial/newbie logic only. Menus and camera are
  still driven by C++; `lua-api.md` lists the bridge functions the scripts call.
- All of this is behavioral evidence for a clean-room implementation. Original
  code and game files are never committed here.
