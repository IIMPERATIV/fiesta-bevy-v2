---
id: NIF-P9.8
title: Corpus version expansion
category: nif
status: todo
priority: p3
depends_on: [NIF-P9.0]
evidence:
  - tools/nifaudit/src/main.rs
  - crates/fiesta-nif/src/manifest.rs
  - docs/generated/NIF_TRANSLATION_AUDIT.md
  - docs/tasks/nif/README.md
acceptance:
  - nifaudit accepts the additional client roots as named corpora
  - Open Beta, Moe Promise, Shine 2005/2006 and Bright Kingdom 2006 are audited or have a documented skip reason
  - a diff report lists new block types, new fields and version-specific layouts against COMPACT and Legacy 2015
  - new types become follow-up tasks; no runtime change is made in this task
  - the full gate documents which corpora are required and which are local-only
  - tools/verify is green
---

# NIF-P9.8 Corpus version expansion

## Context

The audit currently covers COMPACT and Legacy 2015 DE. The local collection has
more clients:

- Fiesta Online Open Beta
- Moe Promise
- Shine Online 2005
- Shine Online 2006
- Bright Kingdom 2006
- HK 2008 and the remaining Shine patches

More clients can introduce older Gamebryo versions, different block layouts or
new types. That is exactly how a per-NIF trap starts: a type exists only in one
version and nobody sees it until a user loads that client.

This task expands the audit, not the runtime. New types get their own tasks.

## Scope

- Add named corpus roots to `nifaudit` (`--corpus NAME PATH` or an equivalent
  manifest) without hardcoding a machine path.
- Run each available version and collect:
  - file count, parse failures
  - block types and instances
  - new types versus the current 113
  - version/layout differences for the same type
- Write the diff to `docs/generated/` or a research note.
- Create follow-up tasks for new types or layouts; do not implement them here.
- Decide which corpora run in the full gate and which stay local-only to keep
  CI practical.

## Acceptance

- At least Open Beta and Moe Promise are audited; the other versions are either
  audited or skipped with a reason.
- The report names every new block type and every layout difference.
- No runtime code changes are made.
- The full gate remains green and the corpus list is documented.
- New types are linked to follow-up tasks.

## Out of scope

- Implementing new types.
- Copying or committing game assets.
- Changing the content-profile UI.
- Requiring every local client in CI.
