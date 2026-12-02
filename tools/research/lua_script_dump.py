#!/usr/bin/env python3
"""Dump structure and API usage from Lua 5.2 precompiled .script files.

Read-only. No game data is copied or written; output goes to stdout (or --out).
This is research tooling for the clean-room port: it gives the Rust side the
function/line/global-name surface of the original scripts without shipping the
original files.

Usage:
  python tools/research/lua_script_dump.py <file.script> [<file2.script> ...]
  python tools/research/lua_script_dump.py --dir <LuaScript> [--out dump.json]
"""

from __future__ import annotations

import argparse
import json
import struct
import sys
from pathlib import Path

SIGNATURE = b"\x1bLua"
TAIL = b"\x19\x93\r\n\x1a\n"
VERSION_52 = 0x52

# Lua 5.2 lopcodes.h, in order.
OPNAMES = [
    "MOVE", "LOADK", "LOADKX", "LOADBOOL", "LOADNIL", "GETUPVAL",
    "GETTABUP", "GETTABLE", "SETTABUP", "SETUPVAL", "SETTABLE", "NEWTABLE",
    "SELF", "ADD", "SUB", "MUL", "DIV", "MOD", "POW", "UNM", "NOT", "LEN",
    "CONCAT", "JMP", "EQ", "LT", "LE", "TEST", "TESTSET", "CALL",
    "TAILCALL", "RETURN", "FORLOOP", "FORPREP", "TFORCALL", "TFORLOOP",
    "SETLIST", "CLOSURE", "VARARG", "EXTRAARG",
]
OP_LOADK = 1
OP_LOADKX = 2
OP_GETTABUP = 6
OP_SETTABUP = 8
OP_CALL = 29
OP_TAILCALL = 30
OP_CLOSURE = 37
BITRK = 1 << 8  # Lua 5.2: SIZE_B = 9, so RK constants start at 256.
OFFSET_SBX = 131071

T_NIL, T_BOOL, T_NUMBER, T_STRING = 0, 1, 3, 4


class BytecodeError(ValueError):
    pass


class Reader:
    def __init__(self, data: bytes, pos: int = 0):
        self.d = data
        self.p = pos

    def byte(self) -> int:
        if self.p >= len(self.d):
            raise BytecodeError("truncated byte")
        v = self.d[self.p]
        self.p += 1
        return v

    def int32(self) -> int:
        if self.p + 4 > len(self.d):
            raise BytecodeError("truncated int32")
        v = struct.unpack_from("<i", self.d, self.p)[0]
        self.p += 4
        return v

    def uint32(self) -> int:
        if self.p + 4 > len(self.d):
            raise BytecodeError("truncated uint32")
        v = struct.unpack_from("<I", self.d, self.p)[0]
        self.p += 4
        return v

    def number(self) -> float:
        if self.p + 8 > len(self.d):
            raise BytecodeError("truncated number")
        v = struct.unpack_from("<d", self.d, self.p)[0]
        self.p += 8
        return v

    def string(self) -> str | None:
        n = self.int32()
        if n == 0:
            return None
        if n < 0 or self.p + n > len(self.d):
            raise BytecodeError("truncated string")
        raw = self.d[self.p : self.p + n - 1]
        self.p += n
        return raw.decode("utf-8", "replace")


def parse_header(r: Reader) -> dict:
    if r.d[r.p : r.p + 4] != SIGNATURE:
        raise BytecodeError("not a Lua precompiled chunk")
    r.p += 4
    version = r.byte()
    fmt = r.byte()
    endian = r.byte()
    sizes = [r.byte() for _ in range(4)]
    integral = r.byte()
    if r.d[r.p : r.p + len(TAIL)] != TAIL:
        raise BytecodeError("bad LUAC tail")
    r.p += len(TAIL)
    info = {
        "version": f"0x{version:02X}",
        "format": fmt,
        "endianness": endian,
        "sizeof_int": sizes[0],
        "sizeof_size_t": sizes[1],
        "sizeof_instruction": sizes[2],
        "sizeof_number": sizes[3],
        "number_integral": integral,
        "header_size": r.p,
    }
    if version != VERSION_52 or fmt != 0 or endian != 1 or sizes != [4, 4, 4, 8]:
        raise BytecodeError(f"unsupported header: {info}")
    return info


def parse_function(r: Reader) -> dict:
    linedefined = r.int32()
    lastlinedefined = r.int32()
    numparams = r.byte()
    is_vararg = r.byte()
    maxstacksize = r.byte()

    ncode = r.int32()
    code = [r.uint32() for _ in range(ncode)]

    nk = r.int32()
    constants = []
    for _ in range(nk):
        t = r.byte()
        if t == T_NIL:
            constants.append({"type": "nil"})
        elif t == T_BOOL:
            constants.append({"type": "bool", "value": bool(r.byte())})
        elif t == T_NUMBER:
            constants.append({"type": "number", "value": r.number()})
        elif t == T_STRING:
            constants.append({"type": "string", "value": r.string()})
        else:
            raise BytecodeError(f"unknown constant tag {t}")

    # Lua 5.2: LoadConstants also reads the child prototypes, then LoadUpvalues.
    nproto = r.int32()
    children = [parse_function(r) for _ in range(nproto)]

    nup = r.int32()
    upvalues = [{"instack": r.byte(), "idx": r.byte()} for _ in range(nup)]

    source = r.string()
    nline = r.int32()
    lineinfo = [r.int32() for _ in range(nline)]
    nloc = r.int32()
    locvars = []
    for _ in range(nloc):
        name = r.string()
        startpc = r.int32()
        endpc = r.int32()
        locvars.append({"name": name, "startpc": startpc, "endpc": endpc})
    nupnames = r.int32()
    upnames = [r.string() for _ in range(nupnames)]

    return {
        "linedefined": linedefined,
        "lastlinedefined": lastlinedefined,
        "numparams": numparams,
        "is_vararg": bool(is_vararg),
        "maxstacksize": maxstacksize,
        "code": code,
        "constants": constants,
        "upvalues": upvalues,
        "children": children,
        "source": source,
        "lineinfo": lineinfo,
        "locvars": locvars,
        "upvalue_names": upnames,
    }


def decode(ins: int) -> dict:
    op = ins & 0x3F
    return {
        "op": OPNAMES[op] if op < len(OPNAMES) else f"OP_{op}",
        "opcode": op,
        "A": (ins >> 6) & 0xFF,
        "B": (ins >> 23) & 0x1FF,
        "C": (ins >> 14) & 0x1FF,
        "Bx": (ins >> 14) & 0x3FFFF,
        "sBx": ((ins >> 14) & 0x3FFFF) - OFFSET_SBX,
    }


def const_string(fn: dict, idx: int) -> str | None:
    k = fn["constants"]
    if 0 <= idx < len(k) and k[idx]["type"] == "string":
        return k[idx]["value"]
    return None


def rk_string(fn: dict, field: int) -> str | None:
    """Resolve an RK field: bit 8 marks a constant index, otherwise it is a register."""
    if field & BITRK:
        return const_string(fn, field & ~BITRK)
    return None


def analyse(fn: dict, path: str) -> dict:
    globals_read, globals_written, strings, numbers = [], [], [], []
    child_names = []
    calls = 0

    for pc, ins in enumerate(fn["code"]):
        d = decode(ins)
        if d["opcode"] == OP_LOADK:
            s = const_string(fn, d["Bx"])
            if s is not None:
                strings.append(s)
            elif 0 <= d["Bx"] < len(fn["constants"]):
                k = fn["constants"][d["Bx"]]
                if k["type"] == "number":
                    numbers.append(k["value"])
        elif d["opcode"] == OP_GETTABUP:
            # Lua 5.2 reads globals as _ENV[key]; B is the upvalue, C is RK(key).
            name = rk_string(fn, d["C"])
            if name is not None:
                globals_read.append(name)
        elif d["opcode"] == OP_SETTABUP:
            name = rk_string(fn, d["B"])
            if name is not None:
                globals_written.append(name)
        elif d["opcode"] == OP_CLOSURE:
            idx = d["Bx"]
            if 0 <= idx < len(fn["children"]):
                child_names.append(None)
        elif d["opcode"] in (OP_CALL, OP_TAILCALL):
            calls += 1

    # Heuristic: a local variable starting at the CLOSURE pc often names the child.
    closure_pcs = [pc for pc, ins in enumerate(fn["code"]) if (ins & 0x3F) == OP_CLOSURE]
    for i, idx in enumerate(
        [decode(ins)["Bx"] for ins in fn["code"] if (ins & 0x3F) == OP_CLOSURE]
    ):
        pc = closure_pcs[i]
        if 0 <= idx < len(fn["children"]):
            names = [v["name"] for v in fn["locvars"] if v["startpc"] == pc and v["name"]]
            child_names[i] = names[0] if names else None

    children = []
    for i, child in enumerate(fn["children"]):
        name = child_names[i] if i < len(child_names) else None
        label = name or f"anon{i}"
        children.append(analyse(child, f"{path}/{label}"))

    return {
        "path": path,
        "name": path.rsplit("/", 1)[-1],
        "lines": [fn["linedefined"], fn["lastlinedefined"]],
        "numparams": fn["numparams"],
        "is_vararg": fn["is_vararg"],
        "maxstacksize": fn["maxstacksize"],
        "instructions": len(fn["code"]),
        "globals_read": sorted(set(globals_read)),
        "globals_written": sorted(set(globals_written)),
        "string_constants": sorted(set(s for s in strings if s)),
        "number_constants": sorted(set(numbers)),
        "locals": sorted(set(v["name"] for v in fn["locvars"] if v["name"])),
        "upvalue_names": [n for n in fn["upvalue_names"] if n],
        "call_sites": calls,
        "children": children,
    }


def dump_file(path: Path) -> dict:
    data = path.read_bytes()
    r = Reader(data)
    header = parse_header(r)
    root = parse_function(r)
    return {
        "file": path.name,
        "size": len(data),
        "header": header,
        "trailing_bytes": len(data) - r.p,
        "root": analyse(root, path.stem),
    }


def flatten(fn: dict, out: list) -> None:
    out.append(fn)
    for c in fn["children"]:
        flatten(c, out)


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("files", nargs="*", type=Path)
    ap.add_argument("--dir", type=Path, help="recursively dump *.script here")
    ap.add_argument("--out", type=Path, help="write JSON here instead of stdout")
    ap.add_argument("--brief", action="store_true", help="functions and globals only")
    args = ap.parse_args()

    files = list(args.files)
    if args.dir:
        files.extend(sorted(args.dir.rglob("*.script")))
    if not files:
        ap.error("give at least one .script file or --dir")

    result = []
    for f in files:
        try:
            result.append(dump_file(f))
        except (BytecodeError, OSError) as e:
            print(f"# {f}: {e}", file=sys.stderr)

    if args.brief:
        for doc in result:
            funcs = []
            flatten(doc["root"], funcs)
            globals_ = sorted({g for fn in funcs for g in fn["globals_read"] + fn["globals_written"]})
            print(f"[{doc['file']}] version={doc['header']['version']} functions={len(funcs)}")
            print("  functions: " + ", ".join(f["name"] for f in funcs))
            print("  globals:   " + ", ".join(globals_))
    else:
        text = json.dumps(result, indent=2, ensure_ascii=False)
        if args.out:
            args.out.write_text(text, encoding="utf-8")
            print(f"wrote {args.out}")
        else:
            print(text)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
