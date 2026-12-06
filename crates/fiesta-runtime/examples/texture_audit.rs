//! Corpus texture audit for IMAGE-001.
//!
//! Walks both client corpora, counts external image files and authored
//! `NiSourceTexture` / `NiPixelData` / `NiTexturingProperty` paths, and writes
//! a table that separates runtime-consumed formats from gaps. It never decodes
//! image pixels and never selects an asset by name; names are only sample
//! evidence in the report.
//!
//! Usage:
//! `cargo run -p fiesta-runtime --example texture_audit -- \
//!    --corpus COMPACT <dir> --corpus LEGACY <dir> --report <md>`

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use fiesta_nif::Block;
use fiesta_runtime::texture::{TextureSlot, texture_slot_desc};

#[derive(Default)]
struct Counts {
    files: usize,
    parsed: usize,
    parse_failed: usize,
    external_files: BTreeMap<String, usize>,
    dds_formats: BTreeMap<String, usize>,
    dds_mips: BTreeMap<u32, usize>,
    dds_zero_mips: usize,
    tga_bpp: BTreeMap<u32, usize>,
    bmp_bpp: BTreeMap<u32, usize>,
    png_files: usize,
    other_files: BTreeMap<String, usize>,
    source_external: usize,
    source_internal: usize,
    source_none: usize,
    source_extensions: BTreeMap<String, usize>,
    use_mipmaps: BTreeMap<u32, usize>,
    alpha_format: BTreeMap<u32, usize>,
    pixel_formats: BTreeMap<u32, usize>,
    pixel_mips: BTreeMap<u32, usize>,
    pixel_palette: usize,
    pixel_faces: BTreeMap<u32, usize>,
    pixel_zero_mips: usize,
    filter_modes: BTreeMap<u32, usize>,
    clamp_modes: BTreeMap<u32, usize>,
    uv_sets: BTreeMap<u32, usize>,
    transformed: usize,
    named: Vec<String>,
    named_seen: usize,
    palette_examples: Vec<String>,
    cube_examples: Vec<String>,
}

fn main() {
    let mut corpora = Vec::new();
    let mut report = PathBuf::from("docs/generated/TEXTURE_AUDIT.md");
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--corpus" => {
                let Some(label) = args.next() else {
                    fail("--corpus needs a label");
                };
                let Some(root) = args.next() else {
                    fail("--corpus needs a directory");
                };
                corpora.push((label, PathBuf::from(root)));
            }
            "--report" => {
                if let Some(path) = args.next() {
                    report = PathBuf::from(path);
                }
            }
            other => fail(&format!("unknown argument {other}")),
        }
    }
    if corpora.is_empty() {
        fail("at least one --corpus LABEL DIR is required");
    }

    let mut results = Vec::new();
    for (label, root) in corpora {
        if !root.is_dir() {
            fail(&format!("corpus root missing: {}", root.display()));
        }
        results.push((label, audit(&root)));
    }
    let output = render(&results);
    if let Some(parent) = report.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Err(error) = std::fs::write(&report, output) {
        fail(&format!("write {}: {error}", report.display()));
    }
    println!("texture audit: {}", report.display());
    for (label, counts) in &results {
        println!(
            "{label}: nifs={} parsed={} external={} pixel_formats={} filter_modes={:?}",
            counts.files,
            counts.parsed,
            counts.external_files.values().sum::<usize>(),
            counts.pixel_formats.values().sum::<usize>(),
            counts.filter_modes
        );
    }
}

fn fail(message: &str) -> ! {
    eprintln!("texture_audit: {message}");
    std::process::exit(2);
}

fn walk(dir: &Path, files: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            walk(&path, files);
        } else {
            files.push(path);
        }
    }
}

fn audit(root: &Path) -> Counts {
    let mut counts = Counts::default();
    let mut files = Vec::new();
    walk(root, &mut files);
    files.sort();
    for path in files {
        let extension = path
            .extension()
            .and_then(|extension| extension.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        match extension.as_str() {
            "nif" => audit_nif(root, &path, &mut counts),
            "dds" | "tga" | "bmp" | "png" => audit_image_file(&path, &extension, &mut counts),
            "jpg" | "jpeg" | "gif" | "psd" | "tif" | "tiff" => {
                *counts.other_files.entry(extension).or_default() += 1;
            }
            _ => {}
        }
    }
    counts
}

fn audit_nif(root: &Path, path: &Path, counts: &mut Counts) {
    let relative = path.strip_prefix(root).unwrap_or(path);
    counts.files += 1;
    let Ok(data) = std::fs::read(path) else {
        counts.parse_failed += 1;
        return;
    };
    let Ok(nif) = fiesta_nif::parse(&data) else {
        counts.parse_failed += 1;
        return;
    };
    counts.parsed += 1;
    for block in &nif.blocks {
        match block {
            Block::SourceTexture(source) => {
                if source.use_external == 1 {
                    counts.source_external += 1;
                    let extension = Path::new(&source.file_name)
                        .extension()
                        .and_then(|extension| extension.to_str())
                        .unwrap_or("")
                        .to_ascii_lowercase();
                    let extension = if extension.is_empty() {
                        "none".to_string()
                    } else {
                        extension
                    };
                    *counts.source_extensions.entry(extension).or_default() += 1;
                } else if source.pixel_data >= 0 {
                    counts.source_internal += 1;
                } else {
                    counts.source_none += 1;
                }
                *counts.use_mipmaps.entry(source.use_mipmaps).or_default() += 1;
                *counts.alpha_format.entry(source.alpha_format).or_default() += 1;
                if counts.named_seen < 40 {
                    let lower = source.file_name.to_ascii_lowercase();
                    if ["cloud", "sky", "reaf", "leaf", "tree", "foliage"]
                        .iter()
                        .any(|needle| lower.contains(needle))
                    {
                        let path = if source.use_external == 1 {
                            "external".to_string()
                        } else if let Some(Block::PixelData(pixel_data)) =
                            nif.blocks.get(source.pixel_data.max(0) as usize)
                        {
                            format!(
                                "internal format={} mips={}",
                                pixel_data.format.pixel_format,
                                pixel_data.mipmaps.len()
                            )
                        } else {
                            "internal".to_string()
                        };
                        counts.named_seen += 1;
                        counts.named.push(format!("{} :: {path}", source.file_name));
                    }
                }
            }
            Block::PixelData(pixel_data) => {
                *counts
                    .pixel_formats
                    .entry(pixel_data.format.pixel_format)
                    .or_default() += 1;
                if pixel_data.palette >= 0 {
                    counts.pixel_palette += 1;
                    if counts.palette_examples.len() < 20 {
                        counts.palette_examples.push(format!(
                            "{}: format={} bpp={} mips={} faces={} data={}",
                            relative.display(),
                            pixel_data.format.pixel_format,
                            pixel_data.format.bits_per_pixel,
                            pixel_data.mipmaps.len(),
                            pixel_data.num_faces,
                            pixel_data.data.len()
                        ));
                    }
                }
                *counts
                    .pixel_faces
                    .entry(pixel_data.num_faces)
                    .or_default() += 1;
                if pixel_data.num_faces == 6 && counts.cube_examples.len() < 10 {
                    counts.cube_examples.push(format!(
                        "{}: format={} mips={} bytes={} first={}x{}",
                        relative.display(),
                        pixel_data.format.pixel_format,
                        pixel_data.mipmaps.len(),
                        pixel_data.data.len(),
                        pixel_data.mipmaps.first().map_or(0, |mip| mip.width),
                        pixel_data.mipmaps.first().map_or(0, |mip| mip.height)
                    ));
                }
                let mips = pixel_data.mipmaps.len() as u32;
                *counts.pixel_mips.entry(mips).or_default() += 1;
                if mips == 0 {
                    counts.pixel_zero_mips += 1;
                }
            }
            Block::Texturing(texturing) => {
                let mut descs = Vec::new();
                for slot in [
                    TextureSlot::Base,
                    TextureSlot::Dark,
                    TextureSlot::Detail,
                    TextureSlot::Gloss,
                    TextureSlot::Glow,
                    TextureSlot::Bump,
                    TextureSlot::Decal(0),
                    TextureSlot::Decal(1),
                    TextureSlot::Decal(2),
                    TextureSlot::Decal(3),
                ] {
                    if let Some(desc) = texture_slot_desc(texturing, slot) {
                        descs.push(desc);
                    }
                }
                for shader in &texturing.shader_textures {
                    if let Some(desc) = &shader.texture {
                        descs.push(desc);
                    }
                }
                for desc in descs {
                    *counts.filter_modes.entry(desc.filter_mode).or_default() += 1;
                    *counts.clamp_modes.entry(desc.clamp_mode).or_default() += 1;
                    *counts.uv_sets.entry(desc.uv_set).or_default() += 1;
                    if desc.has_transform {
                        counts.transformed += 1;
                    }
                }
            }
            _ => {}
        }
    }
}

fn audit_image_file(path: &Path, extension: &str, counts: &mut Counts) {
    *counts.external_files.entry(extension.to_string()).or_default() += 1;
    let Ok(data) = std::fs::read(path) else {
        return;
    };
    match extension {
        "dds" => {
            if let Some((format, mips)) = dds_header(&data) {
                *counts.dds_formats.entry(format).or_default() += 1;
                *counts.dds_mips.entry(mips).or_default() += 1;
                if mips == 0 {
                    counts.dds_zero_mips += 1;
                }
            }
        }
        "tga" => {
            if let Some(bpp) = tga_bpp(&data) {
                *counts.tga_bpp.entry(bpp).or_default() += 1;
            }
        }
        "bmp" => {
            if let Some(bpp) = bmp_bpp(&data) {
                *counts.bmp_bpp.entry(bpp).or_default() += 1;
            }
        }
        "png" => counts.png_files += 1,
        _ => {}
    }
}

fn u32_at(data: &[u8], offset: usize) -> Option<u32> {
    Some(u32::from_le_bytes(data.get(offset..offset + 4)?.try_into().ok()?))
}

fn dds_header(data: &[u8]) -> Option<(String, u32)> {
    if data.len() < 128 || &data[0..4] != b"DDS " {
        return None;
    }
    let flags = u32_at(data, 8)?;
    let mip_count = u32_at(data, 28)?;
    let pixel_flags = u32_at(data, 80)?;
    let fourcc = u32_at(data, 84)?;
    let format = if pixel_flags & 0x4 != 0 {
        let bytes = fourcc.to_le_bytes();
        if bytes.iter().all(|byte| byte.is_ascii_graphic()) {
            String::from_utf8_lossy(&bytes).to_string()
        } else {
            format!("fourcc:{fourcc:08x}")
        }
    } else {
        "uncompressed".to_string()
    };
    let mips = if flags & 0x0002_0000 != 0 {
        mip_count.max(1)
    } else {
        1
    };
    Some((format, mips))
}

fn tga_bpp(data: &[u8]) -> Option<u32> {
    if data.len() < 18 {
        return None;
    }
    Some(data[16] as u32)
}

fn bmp_bpp(data: &[u8]) -> Option<u32> {
    if data.len() < 30 || &data[0..2] != b"BM" {
        return None;
    }
    Some(u16::from_le_bytes([data[28], data[29]]) as u32)
}

fn map_table(out: &mut String, title: &str, map: &BTreeMap<u32, usize>) {
    out.push_str(&format!("### {title}\n\n| Value | Count |\n|---|---:|\n"));
    for (value, count) in map {
        out.push_str(&format!("| `{value}` | {count} |\n"));
    }
    out.push('\n');
}

fn string_table(out: &mut String, title: &str, map: &BTreeMap<String, usize>) {
    out.push_str(&format!("### {title}\n\n| Value | Count |\n|---|---:|\n"));
    for (value, count) in map {
        out.push_str(&format!("| `{value}` | {count} |\n"));
    }
    out.push('\n');
}

fn render(results: &[(String, Counts)]) -> String {
    let mut out = String::from(
        "# Texture runtime audit\n\nGenerated by `cargo run -p fiesta-runtime --example texture_audit`. Do not edit by hand.\n\n",
    );
    out.push_str("| Corpus | NIFs | Parsed | Failed | DDS | TGA | BMP | PNG | Other |\n");
    out.push_str("|---|---:|---:|---:|---:|---:|---:|---:|---:|\n");
    for (label, counts) in results {
        let sum = |key: &str| counts.external_files.get(key).copied().unwrap_or(0);
        out.push_str(&format!(
            "| {label} | {} | {} | {} | {} | {} | {} | {} | {} |\n",
            counts.files,
            counts.parsed,
            counts.parse_failed,
            sum("dds"),
            sum("tga"),
            sum("bmp"),
            sum("png"),
            counts.other_files.values().sum::<usize>()
        ));
    }
    out.push('\n');
    for (label, counts) in results {
        out.push_str(&format!("## {label}\n\n"));
        string_table(&mut out, "External files by extension", &counts.external_files);
        if !counts.other_files.is_empty() {
            string_table(&mut out, "Other image extensions", &counts.other_files);
        }
        string_table(&mut out, "DDS header formats", &counts.dds_formats);
        map_table(&mut out, "DDS mip counts", &counts.dds_mips);
        map_table(&mut out, "TGA bits per pixel", &counts.tga_bpp);
        map_table(&mut out, "BMP bits per pixel", &counts.bmp_bpp);
        out.push_str(&format!(
            "PNG files: {} (the `image` crate features are TGA/DDS/BMP only).\n\n",
            counts.png_files
        ));
        out.push_str(&format!(
            "### NiSourceTexture\n\n| Path | Count |\n|---|---:|\n| external | {} |\n| internal | {} |\n| no data | {} |\n\n",
            counts.source_external, counts.source_internal, counts.source_none
        ));
        string_table(
            &mut out,
            "Referenced external extensions",
            &counts.source_extensions,
        );
        map_table(&mut out, "SourceTexture use_mipmaps", &counts.use_mipmaps);
        map_table(&mut out, "SourceTexture alpha_format", &counts.alpha_format);
        map_table(&mut out, "Embedded pixel formats", &counts.pixel_formats);
        map_table(&mut out, "Embedded mip counts", &counts.pixel_mips);
        map_table(&mut out, "Embedded face counts", &counts.pixel_faces);
        out.push_str(&format!(
            "Embedded palette refs: {}.\n\n",
            counts.pixel_palette
        ));
        if !counts.palette_examples.is_empty() {
            out.push_str("### Palette samples\n\n");
            for example in counts.palette_examples.iter().take(13) {
                out.push_str(&format!("- {example}\n"));
            }
            out.push('\n');
        }
        if !counts.cube_examples.is_empty() {
            out.push_str("### Cube-map samples\n\n");
            for example in counts.cube_examples.iter().take(10) {
                out.push_str(&format!("- {example}\n"));
            }
            out.push('\n');
        }
        map_table(&mut out, "TexDesc filter modes", &counts.filter_modes);
        map_table(&mut out, "TexDesc clamp modes", &counts.clamp_modes);
        map_table(&mut out, "TexDesc UV sets", &counts.uv_sets);
        out.push_str(&format!(
            "Transformed descriptors: {}.\n\n",
            counts.transformed
        ));
        if !counts.named.is_empty() {
            out.push_str("### Cloud/foliage sample names\n\n");
            for name in counts.named.iter().take(20) {
                out.push_str(&format!("- {name}\n"));
            }
            out.push('\n');
        }
        out.push_str("### Runtime classification\n\n| Source | Count | State | Reason |\n|---|---:|---|---|\n");
        let external = |key: &str| counts.external_files.get(key).copied().unwrap_or(0);
        out.push_str(&format!(
            "| External DDS | {} | consumed | DXT1 via `fiesta_image`, DXT3/5 and uncompressed via the `image` DDS decoder |\n",
            external("dds")
        ));
        out.push_str(&format!(
            "| External TGA | {} | consumed | `image` TGA feature |\n",
            external("tga")
        ));
        out.push_str(&format!(
            "| External BMP | {} | consumed | `image` BMP feature |\n",
            external("bmp")
        ));
        out.push_str(&format!(
            "| External PNG | {} | consumed | `image` PNG feature (workspace dependency) |\n",
            external("png")
        ));
        let other_images: usize = counts.other_files.values().sum();
        out.push_str(&format!(
            "| External JPG/GIF/PSD/TIFF | {other_images} | missing | no runtime consumer; `image` features exclude them |\n"
        ));
        for (format, state, reason) in [
            (0, "consumed", "8-bit masks / uncompressed"),
            (1, "consumed", "uncompressed"),
            (2, "consumed", "uncompressed"),
            (3, "consumed", "uncompressed"),
            (4, "consumed", "DXT1 with punch-through alpha"),
            (5, "consumed", "DXT3 via per-mip DDS wrapper"),
            (6, "consumed", "DXT5 via per-mip DDS wrapper"),
        ] {
            out.push_str(&format!(
                "| Embedded pixel format {format} | {} | {state} | {reason} |\n",
                counts.pixel_formats.get(&format).copied().unwrap_or(0)
            ));
        }
        out.push_str(&format!(
            "| Embedded palette refs | {} | consumed | indexed 8-bit lookup through NiPalette; invalid index is typed None |\n",
            counts.pixel_palette
        ));
        out.push_str(&format!(
            "| Cube maps (six faces) | {} | decoded | six faces uploaded as a Bevy cube view; 2D slots use face 0 with TEXTURE_CUBE_CONSUMER |\n",
            counts.pixel_faces.get(&6).copied().unwrap_or(0)
        ));
        let embedded_mips: usize = counts
            .pixel_mips
            .iter()
            .map(|(mips, count)| *mips as usize * count)
            .sum();
        out.push_str(&format!(
            "| Authored embedded mip levels | {embedded_mips} | consumed | uploaded as one Bevy mip chain (IMAGE-002) |\n"
        ));
        out.push_str(&format!(
            "| External mip levels | {} | generated | box-filtered chain when the file has no exposed mips |\n",
            external("dds") + external("tga") + external("bmp") + external("png")
        ));
        out.push('\n');
    }
    out
}
