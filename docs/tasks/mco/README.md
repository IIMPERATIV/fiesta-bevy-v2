# MCO category

## Current state

- `crates/fiesta-mco` parses the container.
- The payload is recorded as `MCO_UNINTERPRETED_PAYLOAD` in the corpus report.
- There is no runtime consumer.

## Open

- Payload semantics.
- Runtime use for character or animation data.
- A decision whether the format is needed for the offline port at all.

## Rules

- Do not guess the payload layout. Use client evidence.
- If the format is not needed, mark it as out of scope with a reason, do not
  delete the parser.
