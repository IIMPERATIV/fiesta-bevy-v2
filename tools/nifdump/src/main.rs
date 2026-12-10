use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use fiesta_nif::{Block, Nif, NifError};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        usage();
        return ExitCode::from(2);
    }

    match args[0].as_str() {
        "-h" | "--help" => {
            usage();
            ExitCode::SUCCESS
        }
        "--sweep" => {
            let Some(dir) = args.get(1) else {
                usage();
                return ExitCode::from(2);
            };
            let quiet = args.iter().any(|a| a == "--quiet");
            sweep(Path::new(dir), quiet)
        }
        "--sweep-blocks" => {
            let Some(dir) = args.get(1) else {
                usage();
                return ExitCode::from(2);
            };
            let quiet = args.iter().any(|a| a == "--quiet");
            sweep_blocks(Path::new(dir), quiet)
        }
        "--kfm" => {
            let Some(path) = args.get(1) else {
                usage();
                return ExitCode::from(2);
            };
            dump_kfm(Path::new(path))
        }
        "--capability" => {
            let Some(path) = args.get(1) else {
                usage();
                return ExitCode::from(2);
            };
            dump_capability(Path::new(path))
        }
        "--sweep-kfm" => {
            let Some(dir) = args.get(1) else {
                usage();
                return ExitCode::from(2);
            };
            let quiet = args.iter().any(|a| a == "--quiet");
            sweep_kfm(Path::new(dir), quiet)
        }
        path => dump(
            Path::new(path),
            args.iter().any(|a| a == "--blocks"),
            args.iter().any(|a| a == "--types"),
            args.iter().any(|a| a == "--parse"),
            args.iter().any(|a| a == "--trace"),
            args.iter().any(|a| a == "--tree"),
        ),
    }
}

fn usage() {
    eprintln!("nifdump 0.1.0");
    eprintln!("  nifdump <file.nif> [--blocks] [--types] [--parse] [--trace] [--tree]");
    eprintln!("  nifdump --capability <file.nif>");
    eprintln!("  nifdump --sweep <dir> [--quiet]");
    eprintln!("  nifdump --sweep-blocks <dir> [--quiet]");
    eprintln!("  nifdump --kfm <file.kfm>");
    eprintln!("  nifdump --sweep-kfm <dir> [--quiet]");
}

fn dump_capability(path: &Path) -> ExitCode {
    let data = match fs::read(path) {
        Ok(data) => data,
        Err(err) => {
            eprintln!("read {}: {err}", path.display());
            return ExitCode::FAILURE;
        }
    };
    match fiesta_nif::CapabilityReport::from_bytes(&data, path.display().to_string()) {
        Ok(report) => {
            print!("{}", report.format_text());
            let blocking = report.blocking();
            if !blocking.is_empty() {
                for ty in blocking {
                    eprintln!("gate: {} {}", ty.name, ty.status.as_str());
                }
                ExitCode::FAILURE
            } else {
                ExitCode::SUCCESS
            }
        }
        Err(err) => {
            eprintln!("parse header {}: {err}", path.display());
            ExitCode::FAILURE
        }
    }
}

fn dump(
    path: &Path,
    show_all_blocks: bool,
    show_types: bool,
    do_parse: bool,
    do_trace: bool,
    do_tree: bool,
) -> ExitCode {
    let data = match fs::read(path) {
        Ok(data) => data,
        Err(err) => {
            eprintln!("read {}: {err}", path.display());
            return ExitCode::FAILURE;
        }
    };

    let header = match fiesta_nif::parse_header(&data) {
        Ok(header) => header,
        Err(err) => {
            eprintln!("parse {}: {err}", path.display());
            return ExitCode::FAILURE;
        }
    };

    println!("file          {}", path.display());
    println!("size          {} bytes", data.len());
    println!("magic         {}", header.magic);
    println!(
        "version       {} (0x{:08X})",
        header.version_text(),
        header.version
    );
    println!("user_version  {}", header.user_version);
    println!("blocks        {}", header.num_blocks);
    println!("block types   {}", header.block_types.len());
    println!("groups        {}", header.groups.len());
    println!("header        {} bytes", header.header_len);
    println!(
        "block data    {} bytes",
        data.len().saturating_sub(header.header_len)
    );

    let limit = if show_all_blocks {
        header.block_type_index.len()
    } else {
        header.block_type_index.len().min(40)
    };
    println!("\nblock table:");
    for i in 0..limit {
        println!("  [{:5}] {}", i, header.type_name(i).unwrap_or("<bad>"));
    }
    if limit < header.block_type_index.len() {
        println!(
            "  ... {} more blocks",
            header.block_type_index.len() - limit
        );
    }

    if show_types {
        let mut types: Vec<_> = header.type_histogram().into_iter().collect();
        types.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
        println!("\ntype histogram:");
        for (name, count) in types {
            println!("  {name:<38} {count}");
        }
    }

    if do_parse {
        let parsed = if do_trace {
            fiesta_nif::parse_traced(&data)
        } else {
            fiesta_nif::parse(&data)
        };
        match parsed {
            Ok(nif) => {
                print_body_summary(&nif);
                if do_tree {
                    print_tree(&nif);
                }
            }
            Err(err) => {
                eprintln!("\nbody parse failed: {err}");
                return ExitCode::FAILURE;
            }
        }
    }

    ExitCode::SUCCESS
}

fn palette_string<'a>(nif: &'a Nif, block: i32, offset: u32) -> Option<&'a str> {
    if block < 0 {
        return None;
    }
    if let Some(Block::StringPalette(palette)) = nif.blocks.get(block as usize) {
        let bytes = palette.palette.as_bytes();
        let start = offset as usize;
        if start < bytes.len() {
            let end = bytes[start..]
                .iter()
                .position(|&byte| byte == 0)
                .map(|i| start + i)
                .unwrap_or(bytes.len());
            return std::str::from_utf8(&bytes[start..end]).ok();
        }
    }
    None
}

fn color_average(colors: &[fiesta_nif::Color4]) -> String {
    if colors.is_empty() {
        return "-".to_string();
    }
    let mut r = 0.0;
    let mut g = 0.0;
    let mut b = 0.0;
    let mut a = 0.0;
    for color in colors {
        r += color.r;
        g += color.g;
        b += color.b;
        a += color.a;
    }
    let n = colors.len() as f32;
    format!("({:.2},{:.2},{:.2},{:.2})", r / n, g / n, b / n, a / n)
}

fn uv_bounds(uvs: &[(f32, f32)]) -> String {
    if uvs.is_empty() {
        return "-".to_string();
    }
    let mut min_u = f32::INFINITY;
    let mut min_v = f32::INFINITY;
    let mut max_u = f32::NEG_INFINITY;
    let mut max_v = f32::NEG_INFINITY;
    for &(u, v) in uvs {
        min_u = min_u.min(u);
        min_v = min_v.min(v);
        max_u = max_u.max(u);
        max_v = max_v.max(v);
    }
    format!("({min_u:.3},{min_v:.3})..({max_u:.3},{max_v:.3})")
}

fn print_tree(nif: &Nif) {
    let mut controllers: Vec<Vec<usize>> = vec![Vec::new(); nif.blocks.len()];
    for (index, block) in nif.blocks.iter().enumerate() {
        if let Some(target) = controller_target(block) {
            if target >= 0 && (target as usize) < controllers.len() {
                controllers[target as usize].push(index);
            }
        }
    }
    println!("\nnode tree:");
    let mut seen = vec![false; nif.blocks.len()];
    if !nif.blocks.is_empty() {
        walk_tree(nif, 0, 0, &controllers, &mut seen);
    }
    for (index, block) in nif.blocks.iter().enumerate() {
        if seen[index] {
            continue;
        }
        if let Some((name, _)) = node_name(block) {
            println!(
                "  [{index:5}] {} '{name}' (not in the root tree)",
                block.type_name()
            );
        }
    }
}

fn walk_tree(nif: &Nif, index: usize, depth: usize, controllers: &[Vec<usize>], seen: &mut [bool]) {
    if seen.get(index).copied().unwrap_or(true) {
        return;
    }
    seen[index] = true;
    let Some(block) = nif.blocks.get(index) else {
        return;
    };
    let indent = "  ".repeat(depth);
    let name = node_name(block).map(|(name, _)| name).unwrap_or_default();
    let av = av_of(block);
    let translation = av
        .map(|av| {
            format!(
                " t=({:.1},{:.1},{:.1})",
                av.translation.x, av.translation.y, av.translation.z
            )
        })
        .unwrap_or_default();
    let flags = av
        .map(|av| format!(" flags=0x{:04X}", av.flags))
        .unwrap_or_default();
    let ctrl = controllers
        .get(index)
        .map(|list| {
            list.iter()
                .map(|&c| format!("{c}:{}", nif.blocks[c].type_name()))
                .collect::<Vec<_>>()
                .join(",")
        })
        .unwrap_or_default();
    let ctrl = if ctrl.is_empty() {
        String::new()
    } else {
        format!(" ctrl=[{ctrl}]")
    };
    let children_text = node_children(block)
        .map(|(_, children)| {
            format!(
                " children=[{}]",
                children
                    .iter()
                    .map(|child| child.to_string())
                    .collect::<Vec<_>>()
                    .join(",")
            )
        })
        .unwrap_or_default();
    let effects_text = node_effects(block)
        .map(|effects| {
            format!(
                " effects=[{}]",
                effects
                    .iter()
                    .map(|effect| effect.to_string())
                    .collect::<Vec<_>>()
                    .join(",")
            )
        })
        .unwrap_or_default();
    println!(
        "{indent}[{index:5}] {} '{name}'{translation}{flags}{children_text}{effects_text}{ctrl}",
        block.type_name()
    );
    if let Some((_, children)) = node_children(block) {
        for &child in children {
            if child >= 0 {
                walk_tree(nif, child as usize, depth + 1, controllers, seen);
            }
        }
    }
}

fn av_of(block: &Block) -> Option<&fiesta_nif::AvObject> {
    match block {
        Block::Node(node) => Some(&node.av),
        Block::BillboardNode(node) => Some(&node.node.av),
        Block::LodNode(node) => Some(&node.node.av),
        Block::SortAdjustNode(node) => Some(&node.node.av),
        Block::Camera(camera) => Some(&camera.av),
        Block::TriShape(geom) | Block::TriStrips(geom) => Some(&geom.av),
        _ => None,
    }
}

fn node_name(block: &Block) -> Option<(String, Option<usize>)> {
    match block {
        Block::Node(node) => Some((node.av.base.name.clone(), Some(node.children.len()))),
        Block::BillboardNode(node) => Some((
            node.node.av.base.name.clone(),
            Some(node.node.children.len()),
        )),
        Block::LodNode(node) => Some((
            node.node.av.base.name.clone(),
            Some(node.node.children.len()),
        )),
        Block::SortAdjustNode(node) => Some((
            node.node.av.base.name.clone(),
            Some(node.node.children.len()),
        )),
        Block::Camera(camera) => Some((camera.av.base.name.clone(), None)),
        Block::TriShape(geom) | Block::TriStrips(geom) => Some((geom.av.base.name.clone(), None)),
        Block::Material(material) => Some((material.base.name.clone(), None)),
        Block::SourceTexture(texture) => Some((texture.file_name.clone(), None)),
        _ => None,
    }
}

fn node_effects(block: &Block) -> Option<&[i32]> {
    match block {
        Block::Node(node) => Some(&node.effects),
        _ => None,
    }
}

fn node_children(block: &Block) -> Option<(&fiesta_nif::AvObject, &[i32])> {
    match block {
        Block::Node(node) => Some((&node.av, &node.children)),
        Block::BillboardNode(node) => Some((&node.node.av, &node.node.children)),
        Block::LodNode(node) => Some((&node.node.av, &node.node.children)),
        Block::SortAdjustNode(node) => Some((&node.node.av, &node.node.children)),
        _ => None,
    }
}

fn controller_target(block: &Block) -> Option<i32> {
    match block {
        Block::TransformController(c) | Block::KeyframeController(c) => Some(c.base.target),
        Block::AlphaController(c) => Some(c.base.target),
        Block::VisController(c) => Some(c.base.target),
        Block::TextureTransformController(c) => Some(c.base.target),
        Block::FlipController(c) => Some(c.base.target),
        Block::MultiTargetTransformController(c) => Some(c.base.target),
        Block::MaterialColorController(c) => Some(c.base.target),
        Block::GeomMorpherController(c) => Some(c.base.target),
        Block::BoneLodController(c) => Some(c.base.target),
        _ => None,
    }
}

fn print_body_summary(nif: &Nif) {
    println!("\nbody parse    OK");
    println!("blocks parsed {}", nif.blocks.len());
    println!("footer        {:02X?}", nif.footer);
    println!("\nblock bodies:");
    for (i, block) in nif.blocks.iter().enumerate() {
        match block {
            Block::Opaque(name, bytes) => println!(
                "  [{i:5}] {name:<20} {} bytes {bytes:02X?}",
                bytes.len()
            ),
            Block::ShaderExtra(e) => println!(
                "  [{i:5}] NPTR_ISShader_v2   library={:?} shader={:?} constants={:?}",
                e.library, e.shader, e.constants
            ),
            Block::ToonExtra(_) => println!("  [{i:5}] NsPgToonExtraData  marker"),
            Block::Camera(c) => println!(
                "  [{i:5}] NiCamera             {:<24} flags=0x{:04X} frustum={:?} ortho={} viewport={:?} lod={:.3} scene={}",
                c.av.base.name,
                c.flags,
                c.frustum,
                c.orthographic,
                c.viewport,
                c.lod_adjust,
                c.scene
            ),
            Block::Node(n) => {
                let m = n.av.rotation.m;
                println!(
                    "  [{i:5}] NiNode               {:<24} children={} props={} flags=0x{:04X} t=({:.2},{:.2},{:.2}) s={:.3} r=[{:.3},{:.3},{:.3};{:.3},{:.3},{:.3};{:.3},{:.3},{:.3}]",
                    n.av.base.name,
                    n.children.len(),
                    n.av.properties.len(),
                    n.av.flags,
                    n.av.translation.x,
                    n.av.translation.y,
                    n.av.translation.z,
                    n.av.scale,
                    m[0], m[1], m[2], m[3], m[4], m[5], m[6], m[7], m[8],
                )
            }
            Block::TriStrips(g) => println!(
                "  [{i:5}] NiTriStrips         {:<24} data={} skin={} props={} flags=0x{:04X} t=({:.2},{:.2},{:.2}) s={:.3}",
                g.av.base.name,
                g.data,
                g.skin,
                g.av.properties.len(),
                g.av.flags,
                g.av.translation.x,
                g.av.translation.y,
                g.av.translation.z,
                g.av.scale
            ),
            Block::TriShape(g) => println!(
                "  [{i:5}] NiTriShape          {:<24} data={} skin={} props={} flags=0x{:04X} t=({:.2},{:.2},{:.2}) s={:.3}",
                g.av.base.name,
                g.data,
                g.skin,
                g.av.properties.len(),
                g.av.flags,
                g.av.translation.x,
                g.av.translation.y,
                g.av.translation.z,
                g.av.scale
            ),
            Block::TriStripsData(d) => println!(
                "  [{i:5}] NiTriStripsData     verts={} tris={} strips={} points={} uvs={} colors={} color_avg={} uv0={} uv1={}",
                d.geom.vertices.len(),
                d.geom.num_triangles,
                d.strip_lengths.len(),
                d.points.len(),
                d.geom.uvs.len(),
                d.geom.colors.len(),
                color_average(&d.geom.colors),
                d.geom.uvs.first().map(|set| uv_bounds(set)).unwrap_or_else(|| "-".to_string()),
                d.geom.uvs.get(1).map(|set| uv_bounds(set)).unwrap_or_else(|| "-".to_string())
            ),
            Block::TriShapeData(d) => println!(
                "  [{i:5}] NiTriShapeData      verts={} tris={} points={} uvs={} colors={} color_avg={} uv0={} uv1={}",
                d.geom.vertices.len(),
                d.geom.num_triangles,
                d.triangles.len(),
                d.geom.uvs.len(),
                d.geom.colors.len(),
                color_average(&d.geom.colors),
                d.geom.uvs.first().map(|set| uv_bounds(set)).unwrap_or_else(|| "-".to_string()),
                d.geom.uvs.get(1).map(|set| uv_bounds(set)).unwrap_or_else(|| "-".to_string())
            ),
            Block::Material(m) => println!(
                "  [{i:5}] NiMaterialProperty  {:<24} ambient=({:.2},{:.2},{:.2}) diffuse=({:.2},{:.2},{:.2}) specular=({:.2},{:.2},{:.2}) emissive=({:.2},{:.2},{:.2}) alpha={:.2} gloss={:.1}",
                m.base.name,
                m.ambient.r,
                m.ambient.g,
                m.ambient.b,
                m.diffuse.r,
                m.diffuse.g,
                m.diffuse.b,
                m.specular.r,
                m.specular.g,
                m.specular.b,
                m.emissive.r,
                m.emissive.g,
                m.emissive.b,
                m.alpha,
                m.glossiness
            ),
            Block::ZBuffer(z) => println!(
                "  [{i:5}] NiZBufferProperty   flags=0x{:04X} func={}",
                z.flags, z.function
            ),
            Block::VertexColor(v) => println!(
                "  [{i:5}] NiVertexColorProp   flags=0x{:04X} vertex_mode={} light_mode={}",
                v.flags, v.vertex_mode, v.lighting_mode
            ),
            Block::Texturing(t) => {
                let base = t
                    .base_texture
                    .as_ref()
                    .map(|d| (d.source, d.uv_set, d.clamp_mode))
                    .unwrap_or((-1, 0, 0));
                let dark = t
                    .dark_texture
                    .as_ref()
                    .map(|d| (d.source, d.uv_set, d.clamp_mode))
                    .unwrap_or((-1, 0, 0));
                let detail = t
                    .detail_texture
                    .as_ref()
                    .map(|d| (d.source, d.uv_set, d.clamp_mode))
                    .unwrap_or((-1, 0, 0));
                let glow = t
                    .glow_texture
                    .as_ref()
                    .map(|d| (d.source, d.uv_set, d.clamp_mode))
                    .unwrap_or((-1, 0, 0));
                println!(
                    "  [{i:5}] NiTexturingProperty mode={} count={} base=({},{},c{}) dark=({},{},c{}) detail=({},{},c{}) glow=({},{},c{}) decals={} shader_maps={}",
                    t.apply_mode,
                    t.texture_count,
                    base.0,
                    base.1,
                    base.2,
                    dark.0,
                    dark.1,
                    dark.2,
                    detail.0,
                    detail.1,
                    detail.2,
                    glow.0,
                    glow.1,
                    glow.2,
                    t.decal_textures.len(),
                    t.shader_textures.len()
                );
            }
            Block::SourceTexture(s) => println!(
                "  [{i:5}] NiSourceTexture     {:<24} external={} file={:?}",
                s.base.name, s.use_external, s.file_name
            ),
            Block::Alpha(a) => println!(
                "  [{i:5}] NiAlphaProperty     flags=0x{:04X} threshold={}",
                a.flags, a.threshold
            ),
            Block::StringExtra(e) => println!(
                "  [{i:5}] NiStringExtraData   {:?} = {:?}",
                e.name, e.value
            ),
            Block::TextKeyExtra(e) => {
                println!(
                    "  [{i:5}] NiTextKeyExtraData  {:?} keys={}",
                    e.name,
                    e.keys.len()
                );
                for key in &e.keys {
                    println!("       t={:8.3} {:?}", key.time, key.value);
                }
            }
            Block::IntegerExtra(e) => println!(
                "  [{i:5}] NiIntegerExtraData  {:?} = {}",
                e.name, e.value
            ),
            Block::BooleanExtra(e) => println!(
                "  [{i:5}] NiBooleanExtraData  {:?} = {}",
                e.name, e.value
            ),
            Block::Stencil(s) => println!(
                "  [{i:5}] NiStencilProperty   enabled={} func={} ref={}",
                s.enabled, s.function, s.reference
            ),
            Block::CollisionData(c) => println!(
                "  [{i:5}] NiCollisionData     target={} mode={} propagation={} abv={}",
                c.target,
                c.collision_mode.as_u32(),
                c.propagation.as_u32(),
                c.bounding_volume.is_some()
            ),
            Block::TransformController(c) => println!(
                "  [{i:5}] NiTransformController target={} interp={} flags={:#06x} freq={:.4} phase={:.4} start={:.4} stop={:.4}",
                c.base.target,
                c.interpolator,
                c.base.flags,
                c.base.frequency,
                c.base.phase,
                c.base.start_time,
                c.base.stop_time
            ),
            Block::LookAtInterpolator(l) => println!(
                "  [{i:5}] NiLookAtInterpolator  flags={} look_at={} name={:?} t=({:.2},{:.2},{:.2}) rot={:?} trans_i={} roll_i={} scale_i={}",
                l.flags,
                l.look_at,
                l.look_at_name,
                l.translation.x,
                l.translation.y,
                l.translation.z,
                l.rotation,
                l.translation_interpolator,
                l.roll_interpolator,
                l.scale_interpolator
            ),
            Block::AlphaController(c) => println!(
                "  [{i:5}] NiAlphaController   target={} interp={}",
                c.base.target, c.interpolator
            ),
            Block::VisController(c) => println!(
                "  [{i:5}] NiVisController     target={} interp={}",
                c.base.target, c.interpolator
            ),
            Block::TextureTransformController(c) => println!(
                "  [{i:5}] NiTextureTransformController target={} interp={} slot={} op={}",
                c.base.target, c.interpolator, c.texture_slot, c.operation
            ),
            Block::FlipController(c) => println!(
                "  [{i:5}] NiFlipController    target={} slot={} sources={}",
                c.base.target,
                c.texture_slot,
                c.sources.len()
            ),
            Block::BillboardNode(n) => println!(
                "  [{i:5}] NiBillboardNode     {:?} mode={}",
                n.node.av.base.name, n.mode
            ),
            Block::LodNode(n) => println!(
                "  [{i:5}] NiLODNode           {:?} levels={} index={}",
                n.node.av.base.name,
                n.node.children.len(),
                n.index
            ),
            Block::SortAdjustNode(n) => println!(
                "  [{i:5}] NiSortAdjustNode    {:?} mode={}",
                n.node.av.base.name, n.sorting_mode
            ),
            Block::RoomGroup(n) => println!(
                "  [{i:5}] NiRoomGroup         {:?} rooms={} children={:?}",
                n.node.av.base.name,
                n.rooms.len(),
                n.node.children
            ),
            Block::Specular(s) => println!(
                "  [{i:5}] NiSpecularProperty  flags=0x{:04X}",
                s.flags
            ),
            Block::Dither(d) => println!(
                "  [{i:5}] NiDitherProperty    flags=0x{:04X}",
                d.flags
            ),
            Block::Fog(f) => println!(
                "  [{i:5}] NiFogProperty       depth={:.2} color=({:.2},{:.2},{:.2})",
                f.depth, f.color.r, f.color.g, f.color.b
            ),
            Block::PixelData(p) => println!(
                "  [{i:5}] NiPixelData         format={} bpp={} mips={} bytes={}",
                p.format.pixel_format,
                p.format.bits_per_pixel,
                p.mipmaps.len(),
                p.data.len()
            ),
            Block::RangeLodData(r) => println!(
                "  [{i:5}] NiRangeLODData      levels={} center=({:.1},{:.1},{:.1})",
                r.levels.len(),
                r.center.x,
                r.center.y,
                r.center.z
            ),
            Block::TransformInterpolator(t) => println!(
                "  [{i:5}] NiTransformInterp   data={} t=({:.2},{:.2},{:.2}) rot=({:.3},{:.3},{:.3},{:.3}) scale={:.3}",
                t.data,
                t.translation.x,
                t.translation.y,
                t.translation.z,
                t.rotation[0],
                t.rotation[1],
                t.rotation[2],
                t.rotation[3],
                t.scale
            ),
            Block::FloatInterpolator(f) => println!(
                "  [{i:5}] NiFloatInterp       value={:.3} data={}",
                f.value, f.data
            ),
            Block::BoolInterpolator(b) => println!(
                "  [{i:5}] NiBoolInterp        value={} data={}",
                b.value, b.data
            ),
            Block::PathInterpolator(p) => println!(
                "  [{i:5}] NiPathInterp        flags=0x{:04X} bank_dir={} max_bank={:.4} smoothing={:.4} follow_axis={} path_data={} percent_data={}",
                p.flags,
                p.bank_dir,
                p.max_bank_angle,
                p.smoothing,
                p.follow_axis,
                p.path_data,
                p.percent_data
            ),
            Block::MultiTargetTransformController(c) => println!(
                "  [{i:5}] NiMultiTargetCtl    target={} extra={}",
                c.base.target,
                c.extra_targets.len()
            ),
            Block::SkinInstance(s) => {
                let names: Vec<String> = s
                    .bones
                    .iter()
                    .map(|&bone| {
                        nif.blocks
                            .get(bone.max(0) as usize)
                            .and_then(|block| match block {
                                Block::Node(node) => Some(node.av.base.name.clone()),
                                Block::BillboardNode(node) => Some(node.node.av.base.name.clone()),
                                _ => None,
                            })
                            .unwrap_or_else(|| format!("<{bone}>"))
                    })
                    .collect();
                println!(
                    "  [{i:5}] NiSkinInstance      data={} skeleton_root={} bones={} [{}]",
                    s.data,
                    s.skeleton_root,
                    s.bones.len(),
                    names.join(", ")
                )
            }
            Block::SkinData(s) => {
                let first = s.bones.first();
                println!(
                    "  [{i:5}] NiSkinData          bones={} root_t=({:.2},{:.2},{:.2}) root_s={:.3} bone0_t=({:.2},{:.2},{:.2}) bone0_s={:.3}",
                    s.bones.len(),
                    s.translation.x,
                    s.translation.y,
                    s.translation.z,
                    s.scale,
                    first.map(|b| b.translation.x).unwrap_or(0.0),
                    first.map(|b| b.translation.y).unwrap_or(0.0),
                    first.map(|b| b.translation.z).unwrap_or(0.0),
                    first.map(|b| b.scale).unwrap_or(1.0),
                )
            }
            Block::MaterialColorController(c) => println!(
                "  [{i:5}] NiMaterialColorCtl  target={} color={} interp={}",
                c.base.target, c.target_color, c.interpolator
            ),
            Block::TextureEffect(t) => println!(
                "  [{i:5}] NiTextureEffect     {:?} source={} type={} coord={} filter={} clamp={} plane={} normal={:?} const={:.3} affected={:?}",
                t.effect.av.base.name,
                t.source_texture,
                t.texture_type,
                t.coord_gen,
                t.filtering,
                t.clamping,
                t.enable_plane,
                t.plane_normal,
                t.plane_constant,
                t.effect.affected_nodes
            ),
            Block::DirectionalLight(l) => println!(
                "  [{i:5}] NiDirectionalLight  {:?} dimmer={:.3} ambient={:?} diffuse={:?} specular={:?}",
                l.effect.av.base.name,
                l.dimmer,
                l.ambient,
                l.diffuse,
                l.specular
            ),
            Block::Room(r) => println!(
                "  [{i:5}] NiRoom              {:?} walls={} fixtures={} t=({:.2},{:.2},{:.2})",
                r.node.av.base.name,
                r.walls.len(),
                r.fixtures.len(),
                r.node.av.translation.x,
                r.node.av.translation.y,
                r.node.av.translation.z
            ),
            Block::Shade(s) => println!(
                "  [{i:5}] NiShadeProperty     flags=0x{:04X}",
                s.flags
            ),
            Block::IntegersExtra(e) => println!(
                "  [{i:5}] NiIntegersExtraData {:?} values={}",
                e.name,
                e.values.len()
            ),
            Block::FloatExtra(e) => println!(
                "  [{i:5}] NiFloatExtraData    {:?} = {:.3}",
                e.name, e.value
            ),
            Block::Palette(p) => println!(
                "  [{i:5}] NiPalette           entries={} alpha={}",
                p.entries.len(),
                p.has_alpha
            ),
            Block::TransformData(d) => {
                println!(
                    "  [{i:5}] NiTransformData     quat={} xyz=({},{},{}) trans={} scale={} type={}",
                    d.quaternion_keys.len(),
                    d.xyz_rotations.first().map_or(0, Vec::len),
                    d.xyz_rotations.get(1).map_or(0, Vec::len),
                    d.xyz_rotations.get(2).map_or(0, Vec::len),
                    d.translations.len(),
                    d.scales.len(),
                    d.rotation_type
                );
                if std::env::var_os("NIF_ANIM_DETAIL").is_some() {
                    if let (Some(first), Some(last)) =
                        (d.quaternion_keys.first(), d.quaternion_keys.last())
                    {
                        let (min, max) = d
                            .translations
                            .iter()
                            .fold(([f32::MAX; 3], [f32::MIN; 3]), |acc, key| {
                                let v = [key.value.x, key.value.y, key.value.z];
                                (
                                    [
                                        acc.0[0].min(v[0]),
                                        acc.0[1].min(v[1]),
                                        acc.0[2].min(v[2]),
                                    ],
                                    [
                                        acc.1[0].max(v[0]),
                                        acc.1[1].max(v[1]),
                                        acc.1[2].max(v[2]),
                                    ],
                                )
                            });
                        let span = (max[0] - min[0])
                            .abs()
                            .max((max[1] - min[1]).abs())
                            .max((max[2] - min[2]).abs());
                        println!(
                            "        quat_time {:.4}..{:.4}  trans_time {:.4}..{:.4}  trans_span={:.3} min=({:.2},{:.2},{:.2}) max=({:.2},{:.2},{:.2})",
                            first.time,
                            last.time,
                            d.translations.first().map_or(0.0, |k| k.time),
                            d.translations.last().map_or(0.0, |k| k.time),
                            if d.translations.is_empty() { 0.0 } else { span },
                            min[0],
                            min[1],
                            min[2],
                            max[0],
                            max[1],
                            max[2]
                        );
                    }
                }
            }
            Block::FloatData(d) => {
                let keys: Vec<String> = d
                    .keys
                    .iter()
                    .take(24)
                    .map(|key| {
                        let mut text = format!("{:.3}={:.3}", key.time, key.value);
                        if let Some((t, c, b)) = key.tbc {
                            text.push_str(&format!("{{tbc:{t:.3},{c:.3},{b:.3}}}"));
                        }
                        if let Some(forward) = key.forward {
                            text.push_str(&format!("{{f:{forward:.3}}}"));
                        }
                        if let Some(backward) = key.backward {
                            text.push_str(&format!("{{b:{backward:.3}}}"));
                        }
                        text
                    })
                    .collect();
                println!(
                    "  [{i:5}] NiFloatData         keys={} [{}]",
                    d.keys.len(),
                    keys.join(" ")
                );
            }
            Block::PosData(d) => {
                let keys: Vec<String> = d
                    .keys
                    .iter()
                    .take(24)
                    .map(|key| {
                        let mut text = format!(
                            "{:.3}=({:.1},{:.1},{:.1})",
                            key.time, key.value.x, key.value.y, key.value.z
                        );
                        if let Some(forward) = key.forward {
                            text.push_str(&format!(
                                "{{f:({:.3},{:.3},{:.3})}}",
                                forward.x, forward.y, forward.z
                            ));
                        }
                        if let Some(backward) = key.backward {
                            text.push_str(&format!(
                                "{{b:({:.3},{:.3},{:.3})}}",
                                backward.x, backward.y, backward.z
                            ));
                        }
                        if let Some((t, c, b)) = key.tbc {
                            text.push_str(&format!("{{tbc:{t:.3},{c:.3},{b:.3}}}"));
                        }
                        text
                    })
                    .collect();
                println!(
                    "  [{i:5}] NiPosData           interp={} keys={} [{}]",
                    d.interpolation,
                    d.keys.len(),
                    keys.join(" ")
                );
            }
            Block::BoolData(d) => {
                let keys: Vec<String> = d
                    .keys
                    .iter()
                    .take(24)
                    .map(|k| format!("{:.3}={}", k.time, k.value))
                    .collect();
                println!(
                    "  [{i:5}] NiBoolData          keys={} [{}]",
                    d.keys.len(),
                    keys.join(" ")
                );
            }
            Block::Point3Interpolator(p) => println!(
                "  [{i:5}] NiPoint3Interp      data={}",
                p.data
            ),
            Block::SkinPartition(p) => println!(
                "  [{i:5}] NiSkinPartition     parts={} verts={}",
                p.partitions.len(),
                p.partitions
                    .iter()
                    .map(|x| x.num_vertices as usize)
                    .sum::<usize>()
            ),
            Block::BoneLodController(b) => println!(
                "  [{i:5}] NiBoneLODController lod={} lods={} shapes={} node_groups={:?} shape_groups={:?}",
                b.lod,
                b.node_groups.len(),
                b.shape_groups.len(),
                b.node_groups
                    .iter()
                    .map(|group| {
                        group
                            .nodes
                            .iter()
                            .map(|&node| {
                                match nif.blocks.get(node as usize) {
                                    Some(Block::Node(node)) => node.av.base.name.clone(),
                                    _ => format!("<{node}>"),
                                }
                            })
                            .collect::<Vec<_>>()
                    })
                    .collect::<Vec<_>>(),
                b.shape_groups
                    .iter()
                    .map(|group| {
                        group
                            .infos
                            .iter()
                            .map(|info| {
                                let name = match nif.blocks.get(info.shape as usize) {
                                    Some(Block::Node(node)) => node.av.base.name.clone(),
                                    _ => format!("<{}>", info.shape),
                                };
                                format!("{name}:{}", info.skin_instance)
                            })
                            .collect::<Vec<_>>()
                    })
                    .collect::<Vec<_>>()
            ),
            Block::PSysEmitterCtlr(c) => println!(
                "  [{i:5}] {:<18} target={} modifier={:?} interp={} visibility={} flags=0x{:04X} time={:.3}..{:.3} freq={:.3} phase={:.3}",
                c.kind.type_name(),
                c.base.target,
                c.modifier_name,
                c.interpolator,
                c.visibility_interpolator,
                c.base.flags,
                c.base.start_time,
                c.base.stop_time,
                c.base.frequency,
                c.base.phase
            ),
            Block::PSysBoxEmitter(e) => println!(
                "  [{i:5}] NiPSysBoxEmitter    name={:?} target={} active={} speed={:.2}+-{:.2} decl={:.3}+-{:.3} planar={:.3}+-{:.3} radius={:.2}+-{:.2} life={:.2}+-{:.2} box=({:.2},{:.2},{:.2})",
                e.base.base.base.name,
                e.base.base.base.target,
                e.base.base.base.active,
                e.base.base.speed,
                e.base.base.speed_variation,
                e.base.base.declination,
                e.base.base.declination_variation,
                e.base.base.planar_angle,
                e.base.base.planar_angle_variation,
                e.base.base.initial_radius,
                e.base.base.radius_variation,
                e.base.base.life_span,
                e.base.base.life_span_variation,
                e.width,
                e.height,
                e.depth
            ),
            Block::PSysSphereEmitter(e) => println!(
                "  [{i:5}] NiPSysSphereEmitter name={:?} target={} active={} speed={:.2}+-{:.2} radius={:.2}",
                e.base.base.base.name,
                e.base.base.base.target,
                e.base.base.base.active,
                e.base.base.speed,
                e.base.base.speed_variation,
                e.radius
            ),
            Block::PSysCylinderEmitter(e) => println!(
                "  [{i:5}] NiPSysCylinderEmitter name={:?} target={} active={} speed={:.2}+-{:.2} radius={:.2} height={:.2}",
                e.base.base.base.name,
                e.base.base.base.target,
                e.base.base.base.active,
                e.base.base.speed,
                e.base.base.speed_variation,
                e.radius,
                e.height
            ),
            Block::PSysSpawnModifier(m) => println!(
                "  [{i:5}] NiPSysSpawnModifier  name={:?} target={} generations={} percent={:.3} count={}..{} speed_var={:.3} dir_var={:.3} life={:.3}+-{:.3}",
                m.base.name,
                m.base.target,
                m.num_spawn_generations,
                m.percentage_spawned,
                m.min_num_to_spawn,
                m.max_num_to_spawn,
                m.spawn_speed_variation,
                m.spawn_dir_variation,
                m.life_span,
                m.life_span_variation
            ),
            Block::PSysGrowFadeModifier(m) => println!(
                "  [{i:5}] NiPSysGrowFade      name={:?} target={} grow={:.3}/{} fade={:.3}/{}",
                m.base.name,
                m.base.target,
                m.grow_time,
                m.grow_generation,
                m.fade_time,
                m.fade_generation
            ),
            Block::PSysRotationModifier(m) => println!(
                "  [{i:5}] NiPSysRotation      name={:?} target={} speed={:.3}+-{:.3} angle={:.3}+-{:.3} random_sign={} random_axis={} axis=({:.2},{:.2},{:.2})",
                m.base.name,
                m.base.target,
                m.rotation_speed,
                m.rotation_speed_variation,
                m.rotation_angle,
                m.rotation_angle_variation,
                m.random_rot_speed_sign,
                m.random_axis,
                m.axis.x,
                m.axis.y,
                m.axis.z
            ),
            Block::PSysGravityModifier(m) => println!(
                "  [{i:5}] NiPSysGravity       name={:?} target={} axis=({:.2},{:.2},{:.2}) decay={:.3} strength={:.3} type={} turbulence={:.3} scale={:.3}",
                m.base.name,
                m.base.target,
                m.gravity_axis.x,
                m.gravity_axis.y,
                m.gravity_axis.z,
                m.decay,
                m.strength,
                m.force_type,
                m.turbulence,
                m.turbulence_scale
            ),
            Block::PSysColliderManager(m) => println!(
                "  [{i:5}] NiPSysColliderMgr   name={:?} target={} collider={}",
                m.base.name, m.base.target, m.collider
            ),
            Block::PSysPlanarCollider(c) => println!(
                "  [{i:5}] NiPSysPlanarCollider bounce={:.3} spawn={} die={} parent={} next={} object={} size=({:.2},{:.2}) x=({:.2},{:.2},{:.2}) y=({:.2},{:.2},{:.2})",
                c.base.bounce,
                c.base.spawn_on_collide,
                c.base.die_on_collide,
                c.base.parent,
                c.base.next_collider,
                c.base.collider_object,
                c.width,
                c.height,
                c.x_axis.x,
                c.x_axis.y,
                c.x_axis.z,
                c.y_axis.x,
                c.y_axis.y,
                c.y_axis.z
            ),
            Block::PSysSphericalCollider(c) => println!(
                "  [{i:5}] NiPSysSphericalCollider bounce={:.3} spawn={} die={} parent={} next={} object={}",
                c.bounce,
                c.spawn_on_collide,
                c.die_on_collide,
                c.parent,
                c.next_collider,
                c.collider_object
            ),
            Block::PSysBombModifier(m) => println!(
                "  [{i:5}] NiPSysBomb          name={:?} target={} object={} axis=({:.2},{:.2},{:.2}) decay={:.3} delta_v={:.3} decay_type={} symmetry={}",
                m.base.name,
                m.base.target,
                m.bomb_object,
                m.bomb_axis.x,
                m.bomb_axis.y,
                m.bomb_axis.z,
                m.decay,
                m.delta_v,
                m.decay_type,
                m.symmetry_type
            ),
            Block::PSysDragModifier(m) => println!(
                "  [{i:5}] NiPSysDrag          name={:?} target={} object={} axis=({:.2},{:.2},{:.2}) percent={:.3} range={:.3} falloff={:.3}",
                m.base.name,
                m.base.target,
                m.drag_object,
                m.drag_axis.x,
                m.drag_axis.y,
                m.drag_axis.z,
                m.percentage,
                m.range,
                m.range_falloff
            ),
            Block::PSysMeshEmitter(e) => println!(
                "  [{i:5}] NiPSysMeshEmitter   name={:?} target={} active={} speed={:.2}+-{:.2} radius={:.2}+-{:.2} life={:.2}+-{:.2} meshes={:?} velocity_type={} emission_type={} axis=({:.2},{:.2},{:.2})",
                e.base.base.name,
                e.base.base.target,
                e.base.base.active,
                e.base.speed,
                e.base.speed_variation,
                e.base.initial_radius,
                e.base.radius_variation,
                e.base.life_span,
                e.base.life_span_variation,
                e.emitter_meshes,
                e.initial_velocity_type,
                e.emission_type,
                e.emission_axis.x,
                e.emission_axis.y,
                e.emission_axis.z
            ),
            Block::PSysMeshUpdateModifier(m) => println!(
                "  [{i:5}] NiPSysMeshUpdateModifier name={:?} target={} active={} meshes={:?}",
                m.base.name, m.base.target, m.base.active, m.meshes
            ),
            Block::PointLight(l) => println!(
                "  [{i:5}] NiPointLight        {:?} dimmer={:.3} diffuse={:?} attenuation=({:.4},{:.4},{:.4})",
                l.light.effect.av.base.name,
                l.light.dimmer,
                l.light.diffuse,
                l.constant_attenuation,
                l.linear_attenuation,
                l.quadratic_attenuation
            ),
            Block::SpotLight(l) => println!(
                "  [{i:5}] NiSpotLight         {:?} dimmer={:.3} diffuse={:?} attenuation=({:.4},{:.4},{:.4}) cutoff={:.4} exponent={:.4} inner={:.4}",
                l.point.light.effect.av.base.name,
                l.point.light.dimmer,
                l.point.light.diffuse,
                l.point.constant_attenuation,
                l.point.linear_attenuation,
                l.point.quadratic_attenuation,
                l.cutoff_angle,
                l.exponent,
                l.inner_spot_angle
            ),
            Block::AmbientLight(l) => println!(
                "  [{i:5}] NiAmbientLight      color=({:.2},{:.2},{:.2}) dimmer={:.3}",
                l.ambient.r, l.ambient.g, l.ambient.b, l.dimmer
            ),
            Block::Portal(p) => println!(
                "  [{i:5}] NiPortal            vertices={} adjoint={}",
                p.vertices.len(),
                p.adjoint
            ),
            Block::ColorExtra(c) => println!(
                "  [{i:5}] NiColorExtraData    {:?} = ({:.2},{:.2},{:.2},{:.2})",
                c.name, c.color.r, c.color.g, c.color.b, c.color.a
            ),
            Block::StringPalette(p) => println!(
                "  [{i:5}] NiStringPalette     len={} bytes={}",
                p.length,
                p.palette.len()
            ),
            Block::AvObjectPalette(p) => {
                println!(
                    "  [{i:5}] NiDefaultAVObjectPalette scene={} objects={}",
                    p.scene,
                    p.objects.len()
                );
                for (name, object) in p.objects.iter().take(8) {
                    println!("       {object:>5} {name:?}");
                }
                if p.objects.len() > 8 {
                    println!("       ... {} more", p.objects.len() - 8);
                }
            }
            Block::ControllerManager(m) => println!(
                "  [{i:5}] NiControllerManager  target={} cumulative={} sequences={:?} palette={}",
                m.base.target,
                m.cumulative,
                m.sequences,
                m.object_palette
            ),
            Block::ControllerSequence(s) => {
                println!(
                    "  [{i:5}] NiControllerSequence {:?} blocks={} time={:.2}..{:.2} weight={:.2} cycle={} freq={:.2} manager={} text={} palette={} accum={:?}",
                    s.name,
                    s.controlled_blocks.len(),
                    s.start_time,
                    s.stop_time,
                    s.weight,
                    s.cycle_type,
                    s.frequency,
                    s.manager,
                    s.text_keys,
                    s.string_palette,
                    s.accum_root_name
                );
                for (k, cb) in s.controlled_blocks.iter().enumerate() {
                    let node = palette_string(nif, cb.string_palette, cb.node_name_offset)
                        .unwrap_or("?");
                    let controller =
                        palette_string(nif, cb.string_palette, cb.controller_type_offset)
                            .unwrap_or("?");
                    let interp_type = nif
                        .blocks
                        .get(cb.interpolator.max(0) as usize)
                        .map(|block| block.type_name())
                        .unwrap_or("-");
                    println!(
                        "       [{k:2}] {node:<28} {controller:<28} ctrl={} interp={} type={interp_type}",
                        cb.controller, cb.interpolator
                    );
                }
            }
            Block::BSplineData(d) => println!(
                "  [{i:5}] NiBSplineData       floats={} compact={} first_floats={:?} first_compact={:?}",
                d.float_control_points.len(),
                d.compact_control_points.len(),
                &d.float_control_points[..d.float_control_points.len().min(8)],
                &d.compact_control_points[..d.compact_control_points.len().min(8)]
            ),
            Block::BSplineBasisData(b) => println!(
                "  [{i:5}] NiBSplineBasisData  control_points={}",
                b.num_control_points
            ),
            Block::BSplineCompTransformInterpolator(b) => println!(
                "  [{i:5}] NiBSplineCompTransform start={:.2} stop={:.2} spline={} basis={} handles=({},{},{}) offsets=({:.2},{:.2},{:.2}) ranges=({:.2},{:.2},{:.2}) t=({:.2},{:.2},{:.2}) rot=({:.3},{:.3},{:.3},{:.3}) scale={:.3}",
                b.start_time,
                b.stop_time,
                b.spline_data,
                b.basis_data,
                b.translation_handle,
                b.rotation_handle,
                b.scale_handle,
                b.translation_offset,
                b.rotation_offset,
                b.scale_offset,
                b.translation_half_range,
                b.rotation_half_range,
                b.scale_half_range,
                b.translation.x,
                b.translation.y,
                b.translation.z,
                b.rotation[0],
                b.rotation[1],
                b.rotation[2],
                b.rotation[3],
                b.scale
            ),
            other => println!("  [{i:5}] {}", other.type_name()),
        }
    }
}

fn sweep(root: &Path, quiet: bool) -> ExitCode {
    if !root.is_dir() {
        eprintln!("not a directory: {}", root.display());
        return ExitCode::from(2);
    }

    let mut files = Vec::new();
    collect_nif_files(root, &mut files);
    files.sort();
    eprintln!("nif files: {}", files.len());

    let mut parsed = 0u64;
    let mut failed = 0u64;
    let mut unsupported = 0u64;
    let mut broken = 0u64;
    let mut total_blocks = 0u64;
    let mut min_blocks = u64::MAX;
    let mut max_blocks = 0u64;
    let mut total_header_bytes = 0u64;
    let mut total_file_bytes = 0u64;
    let mut versions: HashMap<u32, u64> = HashMap::new();
    let mut types: HashMap<String, u64> = HashMap::new();
    let mut by_root: HashMap<String, u64> = HashMap::new();
    let mut failed_by_root: HashMap<String, u64> = HashMap::new();
    let mut errors: HashMap<String, u64> = HashMap::new();
    let mut failures: Vec<(PathBuf, String)> = Vec::new();

    for (i, path) in files.iter().enumerate() {
        let rel = path.strip_prefix(root).unwrap_or(path);
        let bucket = rel
            .components()
            .next()
            .map(|c| c.as_os_str().to_string_lossy().into_owned())
            .unwrap_or_else(|| "<root>".into());
        *by_root.entry(bucket.clone()).or_insert(0) += 1;

        match fs::read(path) {
            Ok(data) => match fiesta_nif::parse_header(&data) {
                Ok(header) => {
                    parsed += 1;
                    total_blocks += header.num_blocks as u64;
                    min_blocks = min_blocks.min(header.num_blocks as u64);
                    max_blocks = max_blocks.max(header.num_blocks as u64);
                    total_header_bytes += header.header_len as u64;
                    total_file_bytes += data.len() as u64;
                    *versions.entry(header.version).or_insert(0) += 1;
                    for (name, count) in header.type_histogram() {
                        *types.entry(name.to_string()).or_insert(0) += count as u64;
                    }
                }
                Err(err) => {
                    failed += 1;
                    if matches!(err, NifError::UnsupportedVersion(_)) {
                        unsupported += 1;
                    } else {
                        broken += 1;
                    }
                    *errors.entry(err.to_string()).or_insert(0) += 1;
                    *failed_by_root.entry(bucket.clone()).or_insert(0) += 1;
                    if failures.len() < 40 {
                        failures.push((path.clone(), err.to_string()));
                    }
                }
            },
            Err(err) => {
                failed += 1;
                broken += 1;
                let message = format!("read error: {err}");
                *errors.entry(message.clone()).or_insert(0) += 1;
                *failed_by_root.entry(bucket.clone()).or_insert(0) += 1;
                if failures.len() < 40 {
                    failures.push((path.clone(), message));
                }
            }
        }

        if !quiet && (i + 1) % 1000 == 0 {
            eprintln!("  ... {}/{}", i + 1, files.len());
        }
    }

    let total = files.len() as u64;
    println!("=== NIF header sweep ===");
    println!("root            {}", root.display());
    println!("files           {total}");
    println!(
        "parsed          {parsed} ({:.2}%)",
        if total > 0 {
            parsed as f64 * 100.0 / total as f64
        } else {
            0.0
        }
    );
    println!("failed          {failed}");
    println!("  old version   {unsupported}");
    println!("  broken        {broken}");
    println!("blocks total    {total_blocks}");
    println!(
        "blocks/file     min {}, max {}, avg {:.1}",
        if min_blocks == u64::MAX {
            0
        } else {
            min_blocks
        },
        max_blocks,
        if parsed > 0 {
            total_blocks as f64 / parsed as f64
        } else {
            0.0
        }
    );
    println!(
        "header share    {:.1}% of {} MB",
        if total_file_bytes > 0 {
            total_header_bytes as f64 * 100.0 / total_file_bytes as f64
        } else {
            0.0
        },
        total_file_bytes / 1_048_576
    );

    let mut version_list: Vec<_> = versions.into_iter().collect();
    version_list.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
    println!("\nversions:");
    for (version, count) in version_list {
        println!("  0x{version:08X}  {count}");
    }

    let mut root_list: Vec<_> = by_root.into_iter().collect();
    root_list.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
    println!("\nfiles by top folder:");
    for (name, count) in root_list {
        println!("  {name:<24} {count}");
    }

    let mut type_list: Vec<_> = types.into_iter().collect();
    type_list.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
    println!("\ndistinct block types: {}", type_list.len());
    println!("\ntop block types:");
    for (name, count) in type_list.iter().take(50) {
        println!("  {name:<40} {count}");
    }

    if !errors.is_empty() {
        let mut error_list: Vec<_> = errors.into_iter().collect();
        error_list.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
        println!("\nfailure reasons:");
        for (message, count) in error_list {
            println!("  {count:>5}  {message}");
        }
    }

    if !failed_by_root.is_empty() {
        let mut list: Vec<_> = failed_by_root.into_iter().collect();
        list.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
        println!("\nfailed files by folder:");
        for (name, count) in list {
            println!("  {name:<24} {count}");
        }
    }

    if !failures.is_empty() {
        println!("\nfailures (first {} of {}):", failures.len(), failed);
        for (path, err) in &failures {
            println!("  {}\n    {err}", path.display());
        }
    }

    println!("\nresult: {}", if broken == 0 { "PASS" } else { "CHECK" });

    if broken == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn sweep_blocks(root: &Path, quiet: bool) -> ExitCode {
    if !root.is_dir() {
        eprintln!("not a directory: {}", root.display());
        return ExitCode::from(2);
    }

    let mut files = Vec::new();
    collect_nif_files(root, &mut files);
    files.sort();
    eprintln!("nif files: {}", files.len());

    let mut parsed = 0u64;
    let mut failed = 0u64;
    let mut old_version = 0u64;
    let mut unsupported = 0u64;
    let mut broken = 0u64;
    let mut blocks_total = 0u64;
    let mut unsupported_types: HashMap<String, u64> = HashMap::new();
    let mut errors: HashMap<String, u64> = HashMap::new();
    let mut failures: Vec<(PathBuf, String)> = Vec::new();
    let mut broken_failures: Vec<(PathBuf, String)> = Vec::new();

    for (i, path) in files.iter().enumerate() {
        match fs::read(path) {
            Ok(data) => match fiesta_nif::parse(&data) {
                Ok(nif) => {
                    parsed += 1;
                    blocks_total += nif.blocks.len() as u64;
                }
                Err(err) => {
                    failed += 1;
                    match &err {
                        NifError::UnsupportedVersion(_) => old_version += 1,
                        NifError::UnsupportedBlock { type_name, .. } => {
                            unsupported += 1;
                            *unsupported_types.entry(type_name.clone()).or_insert(0) += 1;
                        }
                        _ => {
                            broken += 1;
                            if broken_failures.len() < 15 {
                                broken_failures.push((path.clone(), err.to_string()));
                            }
                        }
                    }
                    *errors.entry(err.to_string()).or_insert(0) += 1;
                    if failures.len() < 30 {
                        failures.push((path.clone(), err.to_string()));
                    }
                }
            },
            Err(err) => {
                failed += 1;
                broken += 1;
                let message = format!("read error: {err}");
                *errors.entry(message.clone()).or_insert(0) += 1;
                if failures.len() < 30 {
                    failures.push((path.clone(), message));
                }
            }
        }

        if !quiet && (i + 1) % 500 == 0 {
            eprintln!("  ... {}/{}", i + 1, files.len());
        }
    }

    let total = files.len() as u64;
    println!("=== NIF body sweep ===");
    println!("root            {}", root.display());
    println!("files           {total}");
    println!(
        "parsed          {parsed} ({:.2}%)",
        if total > 0 {
            parsed as f64 * 100.0 / total as f64
        } else {
            0.0
        }
    );
    println!("failed          {failed}");
    println!("  old version   {old_version}");
    println!("  unsupported   {unsupported}");
    println!("  broken        {broken}");
    println!("blocks parsed   {blocks_total}");

    if !unsupported_types.is_empty() {
        let mut list: Vec<_> = unsupported_types.into_iter().collect();
        list.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
        println!("\ntop unsupported block types:");
        for (name, count) in list.iter().take(40) {
            println!("  {name:<40} {count}");
        }
    }

    if !errors.is_empty() {
        let mut list: Vec<_> = errors.into_iter().collect();
        list.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
        println!("\ntop errors:");
        for (message, count) in list.iter().take(20) {
            println!("  {count:>5}  {message}");
        }
    }

    if !failures.is_empty() {
        println!("\nfirst failures:");
        for (path, err) in &failures {
            println!("  {}\n    {err}", path.display());
        }
    }

    if !broken_failures.is_empty() {
        println!("\nfirst broken:");
        for (path, err) in &broken_failures {
            println!("  {}\n    {err}", path.display());
        }
    }

    let pass = old_version == 0 && unsupported == 0 && broken == 0;
    println!("\nresult: {}", if pass { "PASS" } else { "IN PROGRESS" });

    if broken == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn collect_nif_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_nif_files(&path, out);
        } else if path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.eq_ignore_ascii_case("nif"))
            .unwrap_or(false)
        {
            out.push(path);
        }
    }
}

fn dump_kfm(path: &Path) -> ExitCode {
    let data = match fs::read(path) {
        Ok(data) => data,
        Err(err) => {
            eprintln!("read {}: {err}", path.display());
            return ExitCode::FAILURE;
        }
    };
    let kfm = match fiesta_nif::parse_kfm(&data) {
        Ok(kfm) => kfm,
        Err(err) => {
            eprintln!("parse {}: {err}", path.display());
            return ExitCode::FAILURE;
        }
    };
    println!("file          {}", path.display());
    println!("version       {}", kfm.version);
    println!("nif           {}", kfm.nif_file_name);
    println!("master        {}", kfm.master);
    println!("animations    {}", kfm.animations.len());
    let transitions: usize = kfm
        .animations
        .iter()
        .map(|anim| anim.transitions.len())
        .sum();
    let text_keys: usize = kfm
        .animations
        .iter()
        .flat_map(|anim| &anim.transitions)
        .map(|trans| trans.text_keys.len())
        .sum();
    println!("transitions   {transitions}");
    println!("text keys     {text_keys}");
    for anim in &kfm.animations {
        println!("  {:>7}  {}", anim.event_code, anim.kf_file_name);
    }
    ExitCode::SUCCESS
}

fn collect_kfm_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_kfm_files(&path, out);
        } else if path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.eq_ignore_ascii_case("kfm"))
            .unwrap_or(false)
        {
            out.push(path);
        }
    }
}

fn sweep_kfm(dir: &Path, quiet: bool) -> ExitCode {
    let mut files = Vec::new();
    collect_kfm_files(dir, &mut files);
    files.sort();
    let mut parsed = 0usize;
    let mut animations = 0usize;
    let mut failures: Vec<(PathBuf, String)> = Vec::new();
    for (i, path) in files.iter().enumerate() {
        if !quiet && (i + 1) % 100 == 0 {
            eprintln!("  ... {}/{}", i + 1, files.len());
        }
        let data = match fs::read(path) {
            Ok(data) => data,
            Err(err) => {
                failures.push((path.clone(), format!("read: {err}")));
                continue;
            }
        };
        match fiesta_nif::parse_kfm(&data) {
            Ok(kfm) => {
                parsed += 1;
                animations += kfm.animations.len();
            }
            Err(err) => failures.push((path.clone(), err.to_string())),
        }
    }
    println!("kfm files     {}", files.len());
    println!("parsed        {parsed}");
    println!("animations    {animations}");
    println!("failed        {}", failures.len());
    for (path, err) in failures.iter().take(15) {
        println!("  {} : {err}", path.display());
    }
    if failures.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
