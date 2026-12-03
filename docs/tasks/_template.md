---
id: TASK-TEMPLATE
title: Task template
category: meta
status: reference
---

# Task template

Copy this file into `docs/tasks/<category>/ToDo/` and rename it to
`<ID>-<slug>.md`.

```yaml
---
id: CATEGORY-000
title: Short imperative title
category: category
status: todo
priority: p0
depends_on: []
evidence:
  - docs/generated/example.md
acceptance:
  - one observable result
  - one test
---

# CATEGORY-000 Short imperative title

## Context

What is broken or missing today.

## Evidence

Corpus counts, file paths, audit stages. No estimates.

## Scope

What the task changes.

## Acceptance

One line per observable result.

## Out of scope

What belongs to another task.
```
