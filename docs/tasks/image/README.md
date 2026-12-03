# Image category

## Current state

- `crates/fiesta-image` decodes DDS, TGA and BMP.
- `NiPixelData` is decoded into an image for embedded NIF textures.
- `NiSourceTexture` loads external and embedded textures.
- Palette lookup is not applied. `NiPalette` is parsed and unused.
- `NiSourceCubeMap` is parsed but not sampled.

## Open

- Palette application for paletted textures.
- Cube-map sampling.
- The remaining compressed and legacy formats.
- A runtime texture cache with locale and fallback rules.

## Rules

- A decode failure is a typed error, never a blank texture.
- Locale variants fall back with `TEXTURE_LOCALE_VARIANT`.
- No texture is generated or recoloured by a heuristic.
