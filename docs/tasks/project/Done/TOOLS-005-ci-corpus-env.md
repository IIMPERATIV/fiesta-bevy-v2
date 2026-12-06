---
id: TOOLS-005
title: CI corpus fixture environment gate
category: project
status: done
priority: p1
depends_on: []
evidence:
  - tools/verify
  - .github/workflows/verify.yml
acceptance:
  - FIESTA_CLIENT_DIR and FIESTA_SERVER_DIR are exported only when the directory exists
  - a machine without the corpus skips corpus fixture tests instead of running them on a missing root
  - a machine with the corpus still runs every corpus fixture test
  - the light gate is green locally and with a deliberately missing corpus root
  - the full gate still reports a clear error when the corpus roots are absent
---

# TOOLS-005 CI corpus fixture environment gate

## Context

CI failed on `fiesta-runtime --lib` with three corpus fixture tests:

- `nif_extras::tests::real_shader_and_toon_blocks_have_the_measured_layout`
- `script_bridge::tests::runner_loads_installed_script_and_emits_calls`
- `script_bridge::tests::tutorial_advances_with_time`

The tests already skip when `FIESTA_CLIENT_DIR` is unset. The problem was
`tools/verify`: it exported `FIESTA_CLIENT_DIR` from the default Windows path
unconditionally. On Ubuntu that path does not exist, so the tests saw a set
variable, tried to read the fixtures and failed with `MissingModule("common")`
or zero measured shader blocks.

Local runs were green because the same path exists there. The CI failure was
therefore a verification-script problem, not a runtime regression.

## Change

`tools/verify` now checks `[ -d ... ]` before exporting `FIESTA_CLIENT_DIR`
and `FIESTA_SERVER_DIR`. A caller-provided directory that exists is kept; a
missing default is unset so the fixture tests skip as designed. The full gate
still validates the corpus roots explicitly before running the sweeps.

## Acceptance

- Ubuntu CI: no corpus env vars, corpus fixture tests skip, light gate green.
- Local COMPACT install: env vars exported, corpus fixture tests run.
- Missing corpus root with a full gate: clear `corpus roots missing` error.
