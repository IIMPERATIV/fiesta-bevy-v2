#!/usr/bin/env python3
"""Binary probe for the original Fiesta clients (PE32).

Read-only static scans used for evidence records:

- `--strings TEXT`: ASCII and UTF-16LE strings containing TEXT (case
  insensitive), with virtual addresses.
- `--rtti [TEXT]`: MSVC RTTI class names (`.?AV...`), optionally filtered.
- `--imports [TEXT]`: imported functions, optionally filtered.
- `--xrefs NAME`: call sites of an imported function (`call [IAT]` and
  jump thunks), with resolved string pointers in the surrounding code.

Usage:
    python tools/research/binprobe.py CLIENT/Fiesta.bin --strings verdanab
    python tools/research/binprobe.py CLIENT/Fiesta.bin --rtti PgFont
    python tools/research/binprobe.py CLIENT/Fiesta.bin --xrefs CreateFontA

Dependencies: pefile, capstone (pip install pefile capstone).
"""

from __future__ import annotations

import argparse
import hashlib
import re
import sys

try:
    import capstone
    import pefile
    from capstone.x86 import X86_OP_IMM, X86_OP_MEM
except ImportError:  # pragma: no cover - reported in main()
    capstone = None
    pefile = None
    X86_OP_IMM = X86_OP_MEM = None


class Sections:
    def __init__(self, pe) -> None:
        self.image_base = pe.OPTIONAL_HEADER.ImageBase
        self.ranges = []
        for section in pe.sections:
            name = section.Name.rstrip(b"\x00").decode("latin1", "replace")
            va = self.image_base + section.VirtualAddress
            data = section.get_data()
            self.ranges.append((va, va + len(data), name, data))

    def section_of(self, va: int) -> str | None:
        for start, end, name, _ in self.ranges:
            if start <= va < end:
                return name
        return None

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

    def strings(self, min_len: int = 4):
        for start, end, name, data in self.ranges:
            for match in re.finditer(rb"[\x20-\x7e]{%d,}" % min_len, data):
                yield start + match.start(), name, match.group().decode("latin1")
            for match in re.finditer(rb"(?:[\x20-\x7e]\x00){%d,}" % min_len, data):
                text = match.group().decode("utf-16le", errors="ignore")
                yield start + match.start(), name, text


def load(path: str):
    pe = pefile.PE(path, fast_load=True)
    pe.parse_data_directories(
        directories=[pefile.DIRECTORY_ENTRY["IMAGE_DIRECTORY_ENTRY_IMPORT"]]
    )
    return pe


def import_list(pe):
    out = []
    for entry in getattr(pe, "DIRECTORY_ENTRY_IMPORT", []):
        dll = entry.dll.decode("latin1", "replace")
        for imp in entry.imports:
            if not imp.name:
                continue
            name = imp.name.decode("latin1", "replace")
            address = imp.address
            if address < pe.OPTIONAL_HEADER.ImageBase:
                address += pe.OPTIONAL_HEADER.ImageBase
            out.append((dll, name, address))
    return out


def scan_strings(pe, sections: Sections, needle: str) -> None:
    low = needle.lower()
    hits = [
        (va, sec, text)
        for va, sec, text in sections.strings()
        if low in text.lower()
    ]
    for va, sec, text in hits:
        print(f"0x{va:X} [{sec}] {text!r}")
    print(f"{len(hits)} string(s) containing {needle!r}")


def scan_rtti(sections: Sections, needle: str | None) -> None:
    hits = []
    for va, sec, text in sections.strings():
        if text.startswith(".?A") and "@@" in text:
            if needle is None or needle.lower() in text.lower():
                hits.append((va, sec, text))
    for va, sec, text in hits:
        print(f"0x{va:X} [{sec}] {text}")
    print(f"{len(hits)} RTTI name(s)")


def scan_imports(pe, needle: str | None) -> None:
    rows = import_list(pe)
    if needle:
        low = needle.lower()
        rows = [r for r in rows if low in r[0].lower() or low in r[1].lower()]
    for dll, name, address in rows:
        print(f"0x{address:X} {dll}!{name}")
    print(f"{len(rows)} import(s)")


def resolve_operand(op, sections: Sections) -> str | None:
    if op.type == X86_OP_IMM:
        text = sections.cstring(op.imm)
        return f"0x{op.imm:X} -> {text!r}" if text else f"0x{op.imm:X}"
    if op.type == X86_OP_MEM and op.mem.base == 0 and op.mem.index == 0:
        text = sections.cstring(op.mem.disp)
        return f"[0x{op.mem.disp:X}] -> {text!r}" if text else f"[0x{op.mem.disp:X}]"
    return None


def scan_xrefs(pe, sections: Sections, target: str, context: int) -> int:
    iat = {
        address: name
        for _, name, address in import_list(pe)
        if name.lower() == target.lower()
    }
    if not iat:
        print(f"no import named {target!r}", file=sys.stderr)
        return 1

    md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_32)
    md.detail = True
    md.skipdata = True
    hits = 0
    for section in pe.sections:
        if not section.IMAGE_SCN_MEM_EXECUTE:
            continue
        va = pe.OPTIONAL_HEADER.ImageBase + section.VirtualAddress
        instructions = list(md.disasm(section.get_data(), va))
        # Jump thunks: jmp [IAT] at a fixed address, called via E8.
        thunks = {}
        for insn in instructions:
            if insn.id == 0 or insn.mnemonic != "jmp" or not insn.operands:
                continue
            op = insn.operands[0]
            if (
                op.type == X86_OP_MEM
                and op.mem.base == 0
                and op.mem.index == 0
                and op.mem.disp in iat
            ):
                thunks[insn.address] = iat[op.mem.disp]
        for index, insn in enumerate(instructions):
            if insn.id == 0 or insn.mnemonic != "call" or not insn.operands:
                continue
            op = insn.operands[0]
            name = None
            if (
                op.type == X86_OP_MEM
                and op.mem.base == 0
                and op.mem.index == 0
            ):
                name = iat.get(op.mem.disp)
            elif op.type == X86_OP_IMM:
                name = thunks.get(op.imm)
            if not name:
                continue
            hits += 1
            print(f"\n=== {name} call at 0x{insn.address:X} ===")
            for ctx in instructions[max(0, index - context) : index + 2]:
                if ctx.id == 0:
                    continue
                notes = []
                for operand in ctx.operands:
                    note = resolve_operand(operand, sections)
                    if note:
                        notes.append(note)
                line = f"0x{ctx.address:X}: {ctx.mnemonic} {ctx.op_str}"
                if notes:
                    line += "    ; " + ", ".join(notes)
                print(line)
    print(f"\n{hits} call site(s) for {target}")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary")
    group = parser.add_mutually_exclusive_group(required=True)
    group.add_argument("--strings", metavar="TEXT", help="strings containing TEXT")
    group.add_argument(
        "--rtti", nargs="?", const="", metavar="TEXT", help="RTTI class names"
    )
    group.add_argument(
        "--imports", nargs="?", const="", metavar="TEXT", help="imported functions"
    )
    group.add_argument("--xrefs", metavar="NAME", help="call sites of NAME")
    group.add_argument("--sha256", action="store_true", help="print SHA256 and size")
    parser.add_argument("--context", type=int, default=18)
    args = parser.parse_args()

    if pefile is None or capstone is None:
        print(
            "binprobe: pefile and capstone are required (pip install pefile capstone)",
            file=sys.stderr,
        )
        return 2

    if args.sha256:
        data = open(args.binary, "rb").read()
        print(f"sha256 {hashlib.sha256(data).hexdigest()} size {len(data)}")
        return 0

    pe = load(args.binary)
    sections = Sections(pe)
    if args.strings is not None:
        scan_strings(pe, sections, args.strings)
        return 0
    if args.rtti is not None:
        scan_rtti(sections, args.rtti or None)
        return 0
    if args.imports is not None:
        scan_imports(pe, args.imports or None)
        return 0
    return scan_xrefs(pe, sections, args.xrefs, args.context)


if __name__ == "__main__":
    raise SystemExit(main())
