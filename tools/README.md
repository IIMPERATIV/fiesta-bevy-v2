# Tools

Every tracked file under `tools/` is part of the gate, a format inspector or a
reproducible research step. No tracked tool contains a real user path; the
defaults are `$HOME`-relative and can be overridden with environment
variables. A missing root is named, never guessed.

## Inventory

| Path | Kind | Class | Purpose |
|---|---|---|---|
| `tools/verify` | Bash | required | The single gate: layering, task board, build, tests, corpus sweeps, map checks and report drift. |
| `tools/check_game_layering` | Bash | required | Rejects raw NIF blocks and parser calls in `game/`. |
| `tools/hooks/pre-commit` | Bash | required | Runs the light gate before a commit. |
| `tools/taskboard` | Rust | required | Validates tasks and regenerates `docs/tasks/ROADMAP.md`. |
| `tools/nifaudit` | Rust | required | Generates `docs/generated/NIF_TRANSLATION_AUDIT.md/.json`. |
| `tools/fiestadump` | Rust | required | Generates `docs/generated/FORMAT_COVERAGE.md` and `coverage.json`. |
| `tools/nifdump` | Rust | required | NIF inspection CLI (`--blocks`, `--parse`, `--tree`, `--capability`). |
| `tools/shndump` | Rust | required | SHN inspection CLI. |
| `tools/sounddump` | Rust | required | Audio container inspection CLI. |
| `tools/mapreport` | Rust | required | Map checks for the gate (`eld`, `rou`, `urg`, `adl`). |
| `tools/research/ni_registry.py` | Python | required | Reproduces `docs/generated/NI_RUNTIME_REGISTRY.md` (Ni registry inventory). |
| `tools/research/ui_xrefs.py` | Python | required | Reproduces the UI window xref table (`docs/generated/UI_WINDOW_XREFS*.md`). |
| `tools/research/lua_script_dump.py` | Python | required | Dumps the structure and API surface of Lua 5.2 `.script` chunks. |
| `tools/research/font_xrefs.py` | Python | research | Static font-API xref scan (`pefile`, `capstone`); anchors and call sites. |
| `tools/research/font_probe.js` | JavaScript | research | Frida hooks for `CreateFont`, `DrawText`, `TextOut` and D3DX font calls. |
| `tools/research/font_probe.py` | Python | research | Frida runner for the font probe; writes JSONL. Requires `frida`. |
| `tools/research/binprobe.py` | Python | research | Generic client-binary probe: strings, RTTI names, imports and import call sites (`pefile`, `capstone`). |

The per-tool `Cargo.toml` and `src/` files belong to their tool. Only Python
bytecode (`__pycache__`, `*.pyc`) is ignored; `tools/` is never blanket
ignored.

## Portable gate

Run the fast local mode:

```bash
tools/verify --light
```

Run the full gate with explicit roots:

```bash
FIESTA_CLIENT=/path/to/COMPACT/Client \
FIESTA_SERVER=/path/to/COMPACT/Server \
FIESTA_LEGACY=/path/to/Fiesta\ Online\ 2015/Fiesta\ Online\ DE \
tools/verify
```

The defaults are `$HOME/Downloads/Fiesta/...`. If a root does not exist, the
corpus fixture tests skip and the full gate names the missing roots and exits
non-zero. CI runs `VERIFY_LIGHT=1 tools/verify`; the roots are optional there.

## Research tools

```bash
# Ni runtime registry (W12a):
python tools/research/ni_registry.py --out docs/generated/NI_RUNTIME_REGISTRY.md

# UI window xrefs (W1):
python tools/research/ui_xrefs.py --bin "$FIESTA_COMPACT_BIN" \
  --out docs/generated/UI_WINDOW_XREFS.md

# Lua chunk surface:
python tools/research/lua_script_dump.py --dir /path/to/LuaScript --out dump.json

# Static font-API xrefs (FONT-004); pefile + capstone:
python tools/research/font_xrefs.py "$FIESTA_COMPACT_BIN" --only CreateFont
python tools/research/font_xrefs.py "$FIESTA_LEGACY_BIN" --only CreateFont

# Runtime font probe (FONT-004); requires pip install frida:
python tools/research/font_probe.py --exe "$FIESTA_LEGACY_BIN" \
  --cwd "$FIESTA_LEGACY" --out font-probe.jsonl --seconds 60

# Generic binary evidence (strings, RTTI, import xrefs); pefile + capstone:
python tools/research/binprobe.py "$FIESTA_LEGACY_BIN" --sha256
python tools/research/binprobe.py "$FIESTA_LEGACY_BIN" --strings FS_NamePanel
python tools/research/binprobe.py "$FIESTA_LEGACY_BIN" --xrefs CreateFontA
```

Environment overrides:

| Variable | Used by | Meaning |
|---|---|---|
| `FIESTA_CLIENT` | `tools/verify` | COMPACT client root. |
| `FIESTA_SERVER` | `tools/verify` | COMPACT server root. |
| `FIESTA_LEGACY` | `tools/verify` | Legacy 2015 DE client root. |
| `FIESTA_CLIENT_DIR` | `ui_xrefs.py` | Client root; the binary is `ressystem/Fiesta.bin`. |
| `FIESTA_COMPACT_BIN` | `ni_registry.py`, `ui_xrefs.py` | Explicit COMPACT `Fiesta.bin`. |
| `FIESTA_LEGACY_BIN` | `ni_registry.py` | Explicit 2015 DE `Fiesta.bin`. |

The portable commands are also linked from `docs/research/README.md`.
