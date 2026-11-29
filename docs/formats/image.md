# Image formats and embedded NIF textures

Implementation: `crates/fiesta-image`. Bevy image creation stays in the game
layer; decoding does not.

## External files

DDS, TGA and BMP are decoded through the `image` crate with the `tga`, `dds`
and `bmp` features. `fiestadump` validates DDS (`DDS ` magic, header >= 128
bytes), BMP (`BM`, header >= 54 bytes) and TGA (>= 18 bytes). Malformed
headers are `NIF_TRUNCATED` in the accounting report.

## Embedded `NiPixelData`

NIF textures are embedded in `NiPixelData` mip levels:

- Uncompressed 24/32-bit data uses the pixel format masks. When all masks
  are zero, the measured default is `0x00ff0000 / 0x0000ff00 / 0x000000ff`
  and alpha `0xff000000` for 32-bit. A zero alpha mask becomes 255.
- `pixel_format == 4` is DXT1. The decoder in `fiesta-image` handles the
  three-colour mode with punch-through alpha, which the `image` crate's DXT1
  path rendered as opaque black (D0022).
- `pixel_format == 1` is RGBA, used by the login billboards (D0082).
- `clamp_mode == 3` means wrap (D0020).

`decode_dxt1_rgba` is pure: bytes in, RGBA8 out or a typed `ImageError`. Its
tests cover RGB565 extremes, both endpoint orders, short input and zero
dimensions.
