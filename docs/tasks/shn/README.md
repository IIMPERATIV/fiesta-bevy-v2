# SHN category

## Current state

- `crates/fiesta-shn` parses every SHN in the corpus, including the quest
  container variant.
- `crates/fiesta-server` and the SHN value types exist.
- The parser is not the same as a gameplay consumer. Which tables drive which
  system is not tracked in one place.

## Open

- A per-table consumer audit: client root and server root, column by column.
- Quest, item, NPC, skill, drop and spawn tables as gameplay data.
- Typed links from SHN values to `fiesta-links`.

## Rules

- Client and server tables with the same name stay separate.
- A column without a consumer is documented, not ignored.
- The inventory is generated with `shndump --inventory`, never guessed.
