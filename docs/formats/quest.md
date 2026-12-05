# QuestData script container

Implementation: `crates/fiesta-shn/src/quest.rs`. Inspection:
`shndump --quest <QuestData.shn> [--out <txt>]`.

These three files are named `.shn` but are not SHN tables. There is no crypt
header, no rolling XOR and no column/row layout, so the declared length at
offset 0x20 does not apply. The measured layout is:

```
u32               global prefix
then n records:
  u32 size        total record size, including this word
  5 header fields index, id1, id2, flags, extra
  binary block    variable-length pointer/id fields
  NUL-terminated  script strings
```

The u32 variant uses four-byte header fields, the shader copy uses two-byte
fields. The variant is detected from the first record's index. The size
walker ends exactly at the file size in all three copies, which is the
evidence for the layout.

| Copy | Size | Records | Header |
|---|---:|---:|---|
| Client/ressystem | 2,140,480 | 2,304 | u32 |
| Server/9Data/Shine | 2,140,480 | 2,304 | u32, byte-identical |
| Client/shader/ressystem | 839,178 | 970 | u16 |

Script extraction only accepts NUL-terminated segments that start at a known
keyword (`SAY`, `IF`, `GOTO`, `END`, `ACCEPT`, `DONE`, `LINK`, `CREATE_`,
`DELETE_`, `GET_`, `SET_`, `:MARK`) and contain a known command word. Text is
decoded as CP949 and CRLF is normalised to LF. The binary pointer fields
before the text are skipped, not interpreted.

The original measurements and the standalone reference decoder are archived
under `docs/research/shn-rescue/`.
