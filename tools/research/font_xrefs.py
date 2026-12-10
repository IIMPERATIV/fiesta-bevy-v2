#!/usr/bin/env python3
"""Static font-API xref scan for the Fiesta client binaries.

Finds calls to the GDI/USER32/D3DX font APIs in a PE32 and prints the
surrounding instructions with resolved string pointers. This is the static
half of FONT-004; the runtime half is `tools/research/font_probe.js`.

Usage:
    python tools/research/font_xrefs.py CLIENT_BIN [--context N] [--only NAME]

Dependencies: pefile, capstone (pip install pefile capstone).
"""

from __future__ import annotations

import argparse
import sys

import capstone
import pefile

from capstone.x86 import X86_OP_IMM, X86_OP_MEM, X86_OP_REG

TARGET_NAMES = {
    "CreateFontA",
    "CreateFontIndirectA",
    "CreateFontIndirectExA",
    "CreateFontW",
    "CreateFontIndirectW",
    "AddFontResourceA",
    "AddFontResourceW",
    "DrawTextA",
    "DrawTextW",
    "TextOutA",
    "TextOutW",
    "ExtTextOutA",
    "ExtTextOutW",
    "D3DXCreateFontA",
    "D3DXCreateFontIndirectA",
    "D3DXCreateFontW",
    "D3DXCreateFontIndirectW",
}

TARGET_DLLS = {"gdi32.dll", "user32.dll"}


class Sections:
    def __init__(self, pe: pefile.PE):
        self.image_base = pe.OPTIONAL_HEADER.ImageBase
        self.ranges = []
        for section in pe.sections:
            name = section.Name.rstrip(b"\x00").decode("latin1", "replace")
            va = self.image_base + section.VirtualAddress
            data = section.get_data()
            self.ranges.append((va, va + len(data), name, data))

    def read(self, va: int, size: int) -> bytes | None:
        for start, end, _, data in self.ranges:
            if start <= va < end:
                off = va - start
                return data[off : off + size]
        return None

    def cstring(self, va: int, limit: int = 160) -> str | None:
        data = self.read(va, limit)
        if not data:
            return None
        end = data.find(b"\x00")
        if end >= 0:
            data = data[:end]
        if len(data) < 2:
            return None
        try:
            text = data.decode("latin1")
        except UnicodeDecodeError:
            return None
        if all(32 <= ord(ch) < 127 for ch in text):
            return text
        return None


def import_map(pe: pefile.PE) -> dict[int, str]:
    out: dict[int, str] = {}
    for entry in getattr(pe, "DIRECTORY_ENTRY_IMPORT", []):
        dll = entry.dll.decode("latin1", "replace").lower()
        if dll not in TARGET_DLLS and not dll.startswith("d3dx9"):
            continue
        for imp in entry.imports:
            if not imp.name:
                continue
            name = imp.name.decode("latin1", "replace")
            if name in TARGET_NAMES:
                base = pe.OPTIONAL_HEADER.ImageBase
                va = imp.address if imp.address >= base else base + imp.address
                out[va] = name
    return out


def resolve_operand(insn, op, sections: Sections) -> str | None:
    if op.type == X86_OP_IMM:
        text = sections.cstring(op.imm)
        if text:
            return f"0x{op.imm:X} -> {text!r}"
        return f"0x{op.imm:X}"
    if op.type == X86_OP_MEM and op.mem.base == 0 and op.mem.index == 0:
        text = sections.cstring(op.mem.disp)
        if text:
            return f"[0x{op.mem.disp:X}] -> {text!r}"
        return f"[0x{op.mem.disp:X}]"
    return None


def scan(path: str, context: int, only: str | None) -> int:
    pe = pefile.PE(path, fast_load=True)
    pe.parse_data_directories(
        directories=[pefile.DIRECTORY_ENTRY["IMAGE_DIRECTORY_ENTRY_IMPORT"]]
    )
    sections = Sections(pe)
    iat = import_map(pe)
    if not iat:
        print(f"{path}: no font APIs in the import table", file=sys.stderr)
        return 1

    md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_32)
    md.detail = True
    md.skipdata = True
    hits = 0
    for section in pe.sections:
        if not section.IMAGE_SCN_MEM_EXECUTE:
            continue
        va = pe.OPTIONAL_HEADER.ImageBase + section.VirtualAddress
        code = section.get_data()
        instructions = list(md.disasm(code, va))
        for index, insn in enumerate(instructions):
            if insn.mnemonic != "call" or not insn.operands:
                continue
            op = insn.operands[0]
            if op.type != X86_OP_MEM or op.mem.base != 0 or op.mem.index != 0:
                continue
            name = iat.get(op.mem.disp)
            if not name:
                continue
            if only and only.lower() not in name.lower():
                continue
            hits += 1
            print(f"\n=== {name} call at 0x{insn.address:X} ===")
            start = max(0, index - context)
            for ctx in instructions[start : index + 2]:
                parts = [f"0x{ctx.address:X}:", ctx.mnemonic, ctx.op_str]
                notes = []
                for operand in ctx.operands:
                    note = resolve_operand(ctx, operand, sections)
                    if note:
                        notes.append(note)
                line = " ".join(parts)
                if notes:
                    line += "    ; " + ", ".join(notes)
                print(line)

    print(f"\n{path}: {hits} font-API call site(s)")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary")
    parser.add_argument("--context", type=int, default=24)
    parser.add_argument("--only", help="only calls whose import name contains this text")
    args = parser.parse_args()
    return scan(args.binary, args.context, args.only)


if __name__ == "__main__":
    raise SystemExit(main())
