# Script category

## Current state

- `crates/fiesta-script` implements a typed Lua 5.2.2 VM for the seven shipped
  `.script` chunks.
- The host maps 98 measured `c*` names to typed engine calls.
- `WindowState` carries typed window and menu IDs.
- The tutorial step machine runs on the first map tick.
- Server AI `.lua` files use Lua 5.1 and 30 distinct `c*` functions. They are
  not the same contract as the client scripts.

## Open

- The full host API surface and the remaining queries.
- World hooks for NPC dialog, quests, combat and map scripts.
- The Lua 5.1 server-side path.
- A script runner that consumes typed commands without scene branches.

## Rules

- Unknown host calls are typed errors, never no-ops.
- The script crate has no Bevy dependency.
- Missing arguments are errors, never zero or true defaults.
