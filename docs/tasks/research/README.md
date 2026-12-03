# Research category

## Current state

- `docs/research/binary-evidence.md` is the work list for values extracted
  from the 2015 client and the server executables.
- W1-2008, W1-2015 and W12a are done.
- The remaining W12 items are W12f (`c*` host API map), W12d (shader and
  render-state inventory), W12b/c (camera effects, lighting and fog rules) and
  W12e (loading-screen path rules).

## Open

- The remaining binary evidence items.
- Evidence records for every measured value, with binary identity and one
  runtime observation.

## Rules

- `ValueSource::Measured` only with a recorded evidence path.
- Values from different client profiles never mix.
- No patching, no code copying. Values and formulas only, re-implemented
  clean-room.
