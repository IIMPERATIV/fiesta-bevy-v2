---
id: TOOLS-006
title: Verify latency: CI cache and fast local mode
category: project
status: done
priority: p2
depends_on: []
evidence:
  - .github/workflows/verify.yml
  - tools/verify
  - docs/tasks/project/Done/TOOLS-004-build-performance.md
  - docs/tasks/project/Done/TOOLS-005-ci-corpus-env.md
acceptance:
  - CI restores the Cargo build cache and cancels superseded verify runs
  - a second CI run with the same Cargo.lock does not rebuild the Bevy dependency graph
  - the CI duration before and after the cache is recorded
  - tools/verify accepts --light, --medium and --full without environment variables
  - an unknown argument fails with a usage error; the existing env-var paths still work
  - full-gate semantics, corpus checks and report drift checks are unchanged
  - the local light gate is green; CI is green
---

# TOOLS-006 Verify latency: CI cache and fast local mode

## Context

A green verify run took 5m34s on GitHub Actions. The cold build of the Bevy
graph was the largest block (~2m46s); tests finish in seconds. Every push
therefore paid for a full dependency build.

Locally, the full gate also runs the corpus sweeps on every source change.
`VERIFY_LIGHT=1` and `VERIFY_MEDIUM=1` exist, but the mode is an environment
variable that is easy to forget.

## Scope

- Add `Swatinem/rust-cache@v2` to the verify workflow. Cache `target` and the
  Cargo registry; keep `CARGO_INCREMENTAL=0` so the cache stays small.
- Add a workflow `concurrency` group that cancels superseded runs on the same
  ref.
- Add `--light`, `--medium` and `--full` argument handling to `tools/verify`.
  Keep the existing environment variables working.
- Record the first cached and second cached CI durations. The first run may
  still be cold; the second run with the same lockfile is the useful number.
- Keep the full gate as the only acceptance path. The flags select a mode; they
  do not change what a full run checks.

## Acceptance

- The next verify run restores the cache and skips the Bevy rebuild.
- A superseded push cancels the older run instead of queueing it.
- `tools/verify --light` and the old `VERIFY_LIGHT=1 tools/verify` behave the
  same.
- `tools/verify --bogus` exits 2 with a usage line.
- The full gate still runs the corpus sweeps, report drift checks and map
  checks.

## Out of scope

- Changing test scope or corpus coverage.
- Parallelising the corpus sweeps.
- `cargo nextest` or a new test runner.
- Self-hosted runners.

## Measurements (2026-12-06)

| Run | Cache | Duration |
|---|---|---:|
| light verify before the change | none | 5m34s |
| first run with rust-cache | cold | 4m59s |
| rerun with rust-cache | warm | **2m31s** |

The warm run saves about 3 minutes (-55%). `tools/verify --light` completed in
7 seconds incrementally on the local machine and exercised the new argument
path.

