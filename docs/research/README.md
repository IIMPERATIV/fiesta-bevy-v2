# Research notes

Read-only evidence gathered from the original clients, written down so the
clean-room port can use it as a behavioral specification. No game files are
copied into this repository.

These notes are **F4 input**, not code. The design that consumes them is
`docs/tasks/game/Done/F4-script-bridge.md`. The rule from `docs/PLAN.md` still
applies: where no authored data link exists, mark a fallback instead of
inventing gameplay. A measured fact from a binary is evidence for behavior;
it is not permission to copy source.

## Files

- `client-binaries.md` — PE facts, PDB references, RTTI names, and the split
  between binary logic, scripts and asset data across the known clients.
- `lua-api.md` — the engine API surface of the shipped Lua 5.2 scripts:
  function counts, camera/menu/UI entry points, and how to regenerate the dump.
- `lua-host-api.md` — W12f map: 98 typed `c*` names with host status plus the
  18 binary-only names in the 2015 API string block.
- `camera-light-fog.md` — W12b/c camera, light and fog rules, including the
  unproven `cCameraEffect`/`CameraShake` and `fogon`/`fogoff` gaps.
- `font-selection.md`: FONT-004 font index table, default face and the runtime
  hook plan for the original client.
- `startup-loading.md` — the startup splash: string references, initializer
  order, measured 10/20/70/90/100 checkpoints, localized text and bar interior.
- `shn-rescue/` — the four rejected SHN files: `AuctionCost` type-29 rows and
  the `QuestData` plaintext script container, with the standalone decoder.

## Regenerating

The extraction tools live in `tools/research/` and only read files:

```bash
python tools/research/lua_script_dump.py --dir "<install>/LuaScript" --brief
python tools/research/lua_script_dump.py --dir "<install>/LuaScript" --out /tmp/lua-api.json
python tools/research/binprobe.py "<install>/Fiesta.bin" --strings FS_NamePanel
```

`binprobe.py` is the standard binary probe (strings, RTTI, imports, import
call sites). Evidence records extracted with it follow the template in
`binary-evidence.md` section 3.1.

`lua_script_dump.py` needs only Python 3.10+. It parses the Lua 5.2.2 chunk
format directly (header, functions, constants, upvalues, debug info) and reports
global names and closure structure. It does not write game data.

The Rust equivalent lives in `crates/fiesta-script` (`parse_chunk`). Its
installed-script test reads the same directory when `FIESTA_LUA_SCRIPT_DIR` is
set and skips otherwise, so the workspace gate stays portable.

## Portable tools

The tracked tool inventory and every portable invocation are in
`tools/README.md`. Defaults are `$HOME`-relative; client and server roots come
from `FIESTA_CLIENT`, `FIESTA_SERVER` and `FIESTA_LEGACY`. The binary
extractors accept `FIESTA_COMPACT_BIN` and `FIESTA_LEGACY_BIN` and fail with a
clear message when a binary is missing. No tracked tool contains a real user
path.

## Sources

All measurements were taken on 2026-12-02 from the user's local installations:

- `C:\Users\Fuchs\Downloads\Fiesta\Legacy\Open Beta\Fiesta Online`
- `C:\Users\Fuchs\Downloads\Fiesta\Legacy\Moe Promise`
- `C:\Users\Fuchs\Downloads\Fiesta\Legacy\Fiesta Gamigo 2015\Fiesta Online DE`
- `C:\Users\Fuchs\Downloads\Fiesta\COMPACT`

The original binaries and scripts stay with their owners and were not modified.
