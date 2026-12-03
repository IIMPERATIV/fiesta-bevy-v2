# Runtime category

## Current state

- `crates/fiesta-runtime` owns the shared scene pipeline: node graph, map
  animation, skin, camera, lights and particles.
- The NIF audit manifest in `tools/nifaudit/src/specs.rs` is the coverage
  authority.
- The old `scene_light::audit_scene` was removed in `RUNTIME-001`. The runtime
  no longer assigns block dispositions.

## Open

No open runtime task. New runtime work gets a task in this folder.

## Rules

- The runtime owns engine semantics. `game/` composes.
- A stage claim without a code path is a defect.
