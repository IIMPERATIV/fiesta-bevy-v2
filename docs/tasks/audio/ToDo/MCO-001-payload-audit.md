---
id: MCO-001
title: Payload semantics audit
category: audio
status: todo
priority: p4
evidence:
  - crates/fiesta-mco
  - docs/formats/mco.md
  - docs/generated/FORMAT_COVERAGE.md
acceptance:
  - the payload layout is identified from client evidence or marked unknown
  - the runtime need is decided
  - the next MCO slices are written as tasks
---

# MCO-001 Payload semantics audit

## Context

Three MCO files parse, but the payload is uninterpreted. The port may or may
not need it.

## Scope

- Identify whether the payload is character, animation or metadata.
- Check the client binary for the reader.
- Decide whether the offline port needs a consumer.
- Do not invent a layout.

## Acceptance

- The decision is recorded with evidence.
- If needed, the consumer becomes a task.
- If not needed, the format is marked out of scope with a reason.
