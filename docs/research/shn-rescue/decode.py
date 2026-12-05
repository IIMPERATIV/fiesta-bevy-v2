#!/usr/bin/env python3
"""Rescue decoder for the four rejected SHN files in Fiesta COMPACT.

Modes:
  python decode.py auction <AuctionCost.shn>
  python decode.py quest   <QuestData.shn> <out.txt>
  python decode.py both    <root> <outdir>   # all three QuestData copies + AuctionCost

The standard container and the rolling XOR are copied 1:1 from
crates/fiesta-shn/src/lib.rs so the output matches the Rust reader.
"""

import hashlib
import os
import re
import struct
import sys

TYPE_STR = {9, 24, 26}


def crypt(data: bytearray) -> None:
    """Symmetrical rolling XOR from fiesta_shn::crypt."""
    n = len(data)
    num = n & 0xFF
    for i in range(n - 1, -1, -1):
        data[i] ^= num
        k = ((i & 0xFF) & 0x0F)
        k = (k + 0x55) & 0xFF
        k ^= ((i & 0xFF) * 11) & 0xFF
        k ^= num
        k ^= 0xAA
        num = k & 0xFF


def u32(data, off):
    return struct.unpack_from('<I', data, off)[0]


def decode_standard(data):
    """Return (header, count, reclen, columns, rows, payload) for a normal SHN."""
    declared = u32(data, 32)
    if declared < 36 or declared > len(data):
        raise ValueError(f'declared length {declared} != file size {len(data)}')
    payload = bytearray(data[36:declared])
    crypt(payload)
    header, count, reclen, colcount = struct.unpack_from('<IIII', payload, 0)
    pos = 16
    columns = []
    for _ in range(colcount):
        name = payload[pos:pos + 48].split(b'\0')[0].decode('ascii', 'replace')
        pos += 48
        code = u32(payload, pos)
        pos += 4
        length = struct.unpack_from('<i', payload, pos)[0]
        pos += 4
        columns.append({'name': name, 'code': code, 'length': length})
    return header, count, reclen, columns, pos, payload


def decode_auction(path):
    data = bytearray(open(path, 'rb').read())
    header, count, reclen, columns, pos, payload = decode_standard(data)
    full = 2 + sum(c['length'] for c in columns)

    # SHN Editor reads no bytes for type 29 (0x1D). Files saved by it keep the
    # column descriptor but write 0 bytes per type-29 column, so the row marker
    # is smaller than reclen. The marker is authoritative for the stored width.
    marker = struct.unpack_from('<H', payload, pos)[0]
    widths = [c['length'] for c in columns]
    deficit = full - marker
    if deficit > 0:
        for i, col in enumerate(columns):
            if deficit <= 0:
                break
            if col['code'] == 29 and widths[i] >= deficit:
                widths[i] -= deficit
                deficit = 0
    if deficit != 0:
        raise ValueError(f'cannot explain {deficit} missing bytes per row')

    print(f'file       {path}')
    print(f'header     0x{header:08X}')
    print(f'columns    {len(columns)}')
    print(f'declared   count={count} reclen={reclen}')
    print(f'stored     marker={marker} sum(widths)={2 + sum(widths)}')
    for col, w in zip(columns, widths):
        print(f'  {col["name"]:<20} type={col["code"]:<3} declared_len={col["length"]:<3} stored_len={w}')

    print()
    print('row | ' + ' | '.join(c['name'] for c in columns))
    for r in range(count):
        off = pos + r * marker
        values = []
        for col, w in zip(columns, widths):
            raw = payload[off + 2:off + 2 + w]
            if w == 0:
                values.append('(not stored)')
            elif col['code'] in TYPE_STR:
                values.append(raw.split(b'\0')[0].decode('cp949', 'replace'))
            elif col['code'] == 5:
                values.append(f'{struct.unpack("<f", raw)[0]:.4f}')
            elif w == 1:
                values.append(str(raw[0]))
            elif w == 2:
                values.append(str(struct.unpack('<H', raw)[0]))
            elif w == 4:
                values.append(str(struct.unpack('<I', raw)[0]))
            elif w == 8:
                values.append(str(struct.unpack('<Q', raw)[0]))
            else:
                values.append(raw.hex(' '))
        print(f'{r:>3} | ' + ' | '.join(values))
    return count


SCRIPTS = [b'SAY ', b'IF ', b'GOTO ', b'END', b'ACCEPT', b'DONE', b'LINK ',
           b'CREATE_', b'DELETE_', b'GET_', b'SET_', b':MARK', b':SUCCESS', b':FALSE', b';']
WORDS = ['SAY ', 'IF ', 'END', 'ACCEPT', 'DONE', 'LINK ', ':', ';', 'CREATE_',
         'DELETE_', 'GET_', 'SET_', 'GOTO ', 'VAR']


def decode_quest(path, out_path=None):
    data = open(path, 'rb').read()
    pos = 4  # 4-byte global prefix, then variable-size records
    records = []
    variant = None
    while pos + 32 <= len(data):
        size = u32(data, pos)
        if size < 32 or pos + size > len(data):
            raise ValueError(f'bad record size {size} at {pos:#x}')
        raw_index = u32(data, pos + 4)
        if variant is None:
            variant = 'u32' if raw_index <= 0x10000 else 'u16'
        if variant == 'u32':
            index, id1, id2, flags, extra = struct.unpack_from('<5I', data, pos + 4)
        else:
            index, id1, id2, flags, extra = struct.unpack_from('<5H', data, pos + 4)
        body = data[pos + 32:pos + size]
        parts = []
        i = 0
        while i < len(body):
            j = body.find(b'\0', i)
            if j < 0:
                break
            raw = body[i:j]
            starts = [raw.find(k) for k in SCRIPTS]
            starts = [s for s in starts if s >= 0]
            if starts:
                raw = raw[min(starts):]
            if len(raw) >= 3 and all(x in (13, 10) or 0x20 <= x < 0x7f or x >= 0x80 for x in raw):
                try:
                    txt = raw.decode('cp949')
                except UnicodeDecodeError:
                    txt = raw.decode('latin1')
                if '\ufffd' not in txt and any(w in txt for w in WORDS):
                    parts.append(txt.replace('\r\n', '\n'))
            i = j + 1
        records.append((pos, size, index, id1, id2, flags, extra, parts))
        pos += size

    sha = hashlib.sha256(data).hexdigest()
    print(f'file      {path}')
    print(f'sha256    {sha}')
    print(f'records   {len(records)}')
    print(f'consumed  {pos} / {len(data)} bytes')
    print(f'variant   {variant} header fields')

    if out_path:
        with open(out_path, 'w', encoding='utf-8') as f:
            f.write(f'# QuestData extraction: {path}\n')
            f.write(f'# sha256: {sha}\n')
            f.write(f'# records: {len(records)}, consumed {pos}/{len(data)} bytes\n')
            f.write(f'# layout: u32 global prefix, then records of [u32 size][index/id1/id2/flags/extra][binary][NUL-terminated script strings]\n\n')
            for off, size, index, id1, id2, flags, extra, parts in records:
                f.write(f'=== REC @{off:#x} size={size} idx={index} id1={id1} id2={id2} flags={flags} extra={extra} ===\n')
                for p in parts:
                    f.write(p + '\n')
                f.write('\n')
        print(f'written   {out_path}')
    return records


def both(root, outdir):
    os.makedirs(outdir, exist_ok=True)
    auction = os.path.join(root, 'Client', 'ressystem', 'AuctionCost.shn')
    if os.path.isfile(auction):
        decode_auction(auction)
        print()
    quests = [
        ('client', os.path.join(root, 'Client', 'ressystem', 'QuestData.shn')),
        ('shader', os.path.join(root, 'Client', 'shader', 'ressystem', 'QuestData.shn')),
        ('server', os.path.join(root, 'Server', '9Data', 'Shine', 'QuestData.shn')),
    ]
    for label, path in quests:
        if os.path.isfile(path):
            decode_quest(path, os.path.join(outdir, f'QuestData-{label}.txt'))
            print()


def main():
    if len(sys.argv) < 3:
        print(__doc__)
        return 2
    mode = sys.argv[1]
    if mode == 'auction':
        decode_auction(sys.argv[2])
    elif mode == 'quest':
        decode_quest(sys.argv[2], sys.argv[3] if len(sys.argv) > 3 else None)
    elif mode == 'both':
        both(sys.argv[2], sys.argv[3])
    else:
        print(f'unknown mode {mode}', file=sys.stderr)
        return 2
    return 0


if __name__ == '__main__':
    sys.exit(main())
