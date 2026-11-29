# Map formats: SHMD, INI, HTD, SHBD

Implementation: `crates/fiesta-map`. Source of truth for per-map coverage is
`mapreport`; the generated accounting report lists every documented gap.

## SHMD

A line-based scene description. Recognised sections: `Sky`, `Water`,
`GroundObject`, `GlobalLight`, `Fog`, `BackGroundColor`, `Frustum`. Any line
containing `.nif` is a prop block: path and count, then `count` placement
lines with position, rotation quaternion and scale.

Unknown lines and unparsable numbers are no longer skipped silently:
`parse_shmd_audited` records `MAP_UNKNOWN_LINE` / `MAP_INVALID_NUMBER` with
the line number in the file audit.

## INI

Terrain layer configuration. Keys: `HeightFileName`, `HEIGHTMAP_WIDTH`,
`HEIGHTMAP_HEIGHT`, `OneBlockWidth`, `OneBlockHeight`, layer `Name`,
`DiffuseFileName`, `BlendFileName`, `StartPos_X/Y`, `Width`, `Height`,
`UVScaleDiffuse`, `UVScaleBlend`.

`parse_ini_audited` records unknown keys as `MAP_UNKNOWN_KEY` and malformed
numbers as `MAP_INVALID_NUMBER`. The numeric fallback of `0.0` still exists
for compatibility, but it is now visible in the report instead of silent.

## HTD

Little-endian `u32` sample count followed by `count` `f32` heights. A file
whose payload is shorter than declared is reported as `MAP_INVALID_NUMBER`.

## SHBD

One byte per cell, eight bits horizontally, bit 1 = blocked, rows bottom-up.
SHBD is authoritative where it blocks; `NiCollisionData` volumes are applied
to walkable bits and AABB is only a fallback (D0043/D0047). Sky, water and
ground are excluded from collision.

`walkable.rs` uses `MIN_UP = 0.55` as a marked fallback for stair treads and
gentle ramps. F2 will either promote it to a measured value or keep it
explicitly marked.

## Manifest

`maps/manifest.ini` selects the canonical COMPACT client root. Unknown keys
and invalid values already produce warnings in `manifest.rs`; that is the
behaviour the other map parsers were aligned to in F0.
