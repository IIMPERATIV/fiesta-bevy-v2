//! Typed `NiExtraData` access.
//!
//! Fiesta stores most render hints as `UserPropBuffer` lines on the node's
//! `NiStringExtraData`. This module parses those lines once and classifies
//! every observed extra-data key instead of letting scene code match strings.

use fiesta_nif::{AvObject, Block, BlockRef, Nif};

use crate::block_ref;

pub const USER_PROP_BUFFER: &str = "UserPropBuffer";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExtraClass {
    Metadata,
    RenderState,
    Animation,
    Gameplay,
    /// Not in the registry and not a measured exporter family. A new key here
    /// is surfaced by the corpus census instead of hiding in `Metadata`.
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExtraKey {
    pub key: String,
    pub class: ExtraClass,
    pub source: ExtraSource,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExtraSource {
    String,
    Integer,
    Float,
    Boolean,
    Integers,
    Color,
    TextKey,
}

/// Parsed `key = value` lines of one node's `UserPropBuffer`.
pub fn user_prop_pairs(nif: &Nif, node: usize) -> Vec<(String, String)> {
    let Some(av) = av_object(nif, node) else {
        return Vec::new();
    };
    let mut props = Vec::new();
    for &extra in &av.base.extra_data {
        let Some(Block::StringExtra(extra)) = block_ref(nif, extra) else {
            continue;
        };
        if extra.name != USER_PROP_BUFFER {
            continue;
        }
        for line in extra.value.lines() {
            let (key, value) = match line.split_once('=') {
                Some((key, value)) => (key.trim(), value.trim()),
                None => (line.trim(), ""),
            };
            if is_user_prop_key(key) {
                props.push((key.to_string(), value.to_string()));
            }
        }
    }
    props
}

/// Parsed user-property keys of one node.
pub fn user_props(nif: &Nif, node: usize) -> Vec<String> {
    user_prop_pairs(nif, node)
        .into_iter()
        .map(|(key, _)| key)
        .collect()
}

/// Authored physics hints on Fiesta props and character bones.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PhysicsProps {
    pub mass: Option<f32>,
    pub elasticity: Option<f32>,
    pub friction: Option<f32>,
    pub unyielding: Option<bool>,
    pub phantom: Option<bool>,
    pub inactive: Option<bool>,
    pub disable_collisions: Option<bool>,
    pub simulation_geometry: Option<i32>,
    pub use_display_proxy: Option<bool>,
    pub proxy_geometry: Option<String>,
    pub display_proxy: Option<String>,
}

pub fn physics_props(nif: &Nif, node: usize) -> PhysicsProps {
    let mut props = PhysicsProps::default();
    for (key, value) in user_prop_pairs(nif, node) {
        match key.as_str() {
            "Mass" => props.mass = value.parse().ok(),
            "Ellasticity" => props.elasticity = value.parse().ok(),
            "Friction" => props.friction = value.parse().ok(),
            "Unyielding" => props.unyielding = parse_bool(&value),
            "Phantom" => props.phantom = parse_bool(&value),
            "Inactive" => props.inactive = parse_bool(&value),
            "Disable_Collisions" => props.disable_collisions = parse_bool(&value),
            "Simulation_Geometry" => props.simulation_geometry = value.parse().ok(),
            "Use_Display_Proxy" => props.use_display_proxy = parse_bool(&value),
            "Proxy_Geometry" => props.proxy_geometry = authored_ref(&value),
            "Display_Proxy" => props.display_proxy = authored_ref(&value),
            _ => {}
        }
    }
    props
}

fn parse_bool(value: &str) -> Option<bool> {
    match value.trim().to_ascii_lowercase().as_str() {
        "1" | "true" | "yes" => Some(true),
        "0" | "false" | "no" => Some(false),
        _ => None,
    }
}

fn authored_ref(value: &str) -> Option<String> {
    let value = value.trim();
    (!value.is_empty() && value != "<None>").then(|| value.to_string())
}

pub fn has_user_prop(nif: &Nif, node: usize, key: &str) -> bool {
    user_props(nif, node).iter().any(|prop| prop == key)
}

/// `billboardUp` is a bare user-prop line in the corpus.
pub fn billboard_up(nif: &Nif, node: usize) -> bool {
    has_user_prop(nif, node, "billboardUp") || has_user_prop(nif, node, "billboard")
}

/// `zMode10`, `zMode11`, ... as authored on the node.
pub fn z_mode(nif: &Nif, node: usize) -> Option<u32> {
    user_props(nif, node).iter().find_map(|prop| {
        prop.strip_prefix("zMode")
            .and_then(|value| value.parse::<u32>().ok())
    })
}

/// True for a `UserPropBuffer` byte sequence that is actually a property key,
/// not a shader line, comment or numeric value.
pub fn is_user_prop_key(token: &str) -> bool {
    let token = token.trim();
    if token.len() < 2 || token.len() > 64 {
        return false;
    }
    let mut chars = token.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !first.is_ascii_alphabetic() {
        return false;
    }
    chars.all(|ch| ch.is_ascii_alphanumeric() || "_:.#-[]".contains(ch))
}

/// Fiesta's `UserPropBuffer` is also used as an exporter scratch buffer. Its
/// runtime-relevant keys are the render hints and the physics properties; the
/// remaining authored node and controller data is consumed through the typed
/// NIF blocks instead, so those lines are metadata rather than a missing
/// consumer.
pub fn classify_key(key: &str) -> ExtraClass {
    match key {
        "billboard" | "billboardUp" | "zMode10" | "zMode11" => ExtraClass::RenderState,
        "Mass"
        | "Ellasticity"
        | "Friction"
        | "Unyielding"
        | "Phantom"
        | "Inactive"
        | "Disable_Collisions"
        | "Simulation_Geometry"
        | "Use_Display_Proxy"
        | "Proxy_Geometry"
        | "Display_Proxy" => ExtraClass::Gameplay,
        // Measured exporter metadata families. The runtime consumes these
        // through typed NIF blocks, not through the string.
        "NiOptimizeKeep"
        | "FaceLink"
        | "AlphaBlendMapIndex"
        | "Texture1Index"
        | "Texture2Index"
        | "DetailIndex"
        | "EnvMapIndex"
        | "RainbowMapIndex"
        | "TextureCoordGen"
        | "ambient"
        | "baseColor"
        | "indexOfRefractionRatio"
        | "rainbowScale"
        | "rainbowSpread"
        | "reflectionScale"
        | "refractionScale" => ExtraClass::Metadata,
        _ if key.is_empty()
            || key.starts_with('#')
            || key.ends_with(':')
            || key.starts_with("D3D")
            || key.starts_with("NiBoneLOD#")
            || key.starts_with("zMode") =>
        {
            ExtraClass::Metadata
        }
        // No authored consumer and no measured exporter family. The census
        // lists it; a new key changes the generated report and fails the gate.
        _ => ExtraClass::Unknown,
    }
}

/// Every extra-data key in one NIF, including `UserPropBuffer` lines.
pub fn extra_keys(nif: &Nif) -> Vec<ExtraKey> {
    let mut out = Vec::new();
    for (index, block) in nif.blocks.iter().enumerate() {
        let mut push = |key: String, source: ExtraSource| {
            let class = if source == ExtraSource::TextKey {
                ExtraClass::Metadata
            } else {
                classify_key(&key)
            };
            out.push(ExtraKey { class, key, source });
        };
        match block {
            Block::StringExtra(extra) => {
                if extra.name == USER_PROP_BUFFER {
                    for token in extra.value.split_whitespace() {
                        if is_user_prop_key(token) {
                            push(token.to_string(), ExtraSource::String);
                        }
                    }
                } else {
                    push(extra.name.clone(), ExtraSource::String);
                }
            }
            Block::IntegerExtra(extra) => push(extra.name.clone(), ExtraSource::Integer),
            Block::FloatExtra(extra) => push(extra.name.clone(), ExtraSource::Float),
            Block::BooleanExtra(extra) => push(extra.name.clone(), ExtraSource::Boolean),
            Block::IntegersExtra(extra) => push(extra.name.clone(), ExtraSource::Integers),
            Block::ColorExtra(extra) => push(extra.name.clone(), ExtraSource::Color),
            Block::TextKeyExtra(extra) => push(extra.name.clone(), ExtraSource::TextKey),
            _ => {}
        }
        let _ = index;
    }
    out
}

fn av_object(nif: &Nif, index: usize) -> Option<&AvObject> {
    match nif.blocks.get(index)? {
        Block::Node(node) => Some(&node.av),
        Block::BillboardNode(node) => Some(&node.node.av),
        Block::LodNode(node) => Some(&node.node.av),
        Block::SortAdjustNode(node) => Some(&node.node.av),
        Block::RoomGroup(node) => Some(&node.node.av),
        Block::Room(node) => Some(&node.node.av),
        Block::TriShape(geom) => Some(&geom.av),
        Block::TriStrips(geom) => Some(&geom.av),
        Block::ParticleSystem(system) => Some(&system.geom.av),
        Block::Portal(portal) => Some(&portal.av),
        _ => None,
    }
}

/// Resolve the extra-data blocks attached to a node.
pub fn extra_refs(nif: &Nif, node: usize) -> Vec<BlockRef> {
    av_object(nif, node)
        .map(|av| av.base.extra_data.clone())
        .unwrap_or_default()
}

/// `NPTR_ISShader_v2` attached to a shape's property list.
pub fn shader_extra(nif: &Nif, node: usize) -> Option<&fiesta_nif::ShaderExtra> {
    let av = av_object(nif, node)?;
    av.base
        .extra_data
        .iter()
        .chain(av.properties.iter())
        .find_map(|&reference| match block_ref(nif, reference) {
            Some(Block::ShaderExtra(extra)) => Some(extra),
            _ => None,
        })
}

/// `NsPgToonExtraData` is a zero-length toon marker on a shape.
pub fn has_toon_marker(nif: &Nif, node: usize) -> bool {
    av_object(nif, node).is_some_and(|av| {
        av.base
            .extra_data
            .iter()
            .chain(av.properties.iter())
            .any(|&reference| matches!(block_ref(nif, reference), Some(Block::ToonExtra(_))))
    })
}

/// The shader block's `NPTR_IS` / `PTSEV2` pair selects the client's toon
/// shader. The numeric constants are not interpreted.
pub fn is_toon_shader(extra: &fiesta_nif::ShaderExtra) -> bool {
    extra.library.eq_ignore_ascii_case("NPTR_IS")
        && extra.shader.eq_ignore_ascii_case("PTSEV2")
}

/// One field of the 40-byte `NPTR_ISShader_v2` constant struct.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShaderConstantField {
    /// Byte offset inside the 40-byte constants struct.
    pub offset: usize,
    pub kind: &'static str,
    pub value: String,
}

/// One typed shader-extra block with every constant field and its offset.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShaderExtraTrace {
    pub library: String,
    pub shader: String,
    pub fields: Vec<ShaderConstantField>,
}

/// Deterministic `NPTR_ISShader_v2` trace. The two strings select the toon
/// flag; the 40-byte constants are a documented reference with no proven
/// consumer, so they are printed instead of being guessed into shader
/// parameters.
pub fn shader_extra_trace(nif: &Nif) -> Vec<ShaderExtraTrace> {
    nif.blocks
        .iter()
        .filter_map(|block| {
            let Block::ShaderExtra(extra) = block else {
                return None;
            };
            let c = &extra.constants;
            let field = |offset: usize, kind: &'static str, value: String| ShaderConstantField {
                offset,
                kind,
                value,
            };
            Some(ShaderExtraTrace {
                library: extra.library.clone(),
                shader: extra.shader.clone(),
                fields: vec![
                    field(0, "u8", c.byte0.to_string()),
                    field(1, "u32", c.word1.to_string()),
                    field(5, "u32", c.word2.to_string()),
                    field(9, "u32", c.word3.to_string()),
                    field(13, "u8", c.byte4.to_string()),
                    field(14, "f32", format!("{:.6}", c.float5)),
                    field(18, "f32", format!("{:.6}", c.float6)),
                    field(22, "u32", format!("0x{:08X}", c.word7)),
                    field(26, "f32", format!("{:.6}", c.float8)),
                    field(30, "u8", c.byte9.to_string()),
                    field(31, "u8", c.byte10.to_string()),
                    field(32, "f32", format!("{:.6}", c.float11)),
                    field(36, "f32", format!("{:.6}", c.float12)),
                ],
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use fiesta_nif::{NifHeader, ObjectNet, StringExtra, VERSION_20_0_0_4};

    fn nif(blocks: Vec<Block>) -> Nif {
        let count = blocks.len();
        Nif {
            header: NifHeader {
                magic: "Gamebryo File Format".to_string(),
                version: VERSION_20_0_0_4,
                legacy: false,
                legacy_101: false,
                endian: 1,
                user_version: 0,
                num_blocks: count as u32,
                block_types: Vec::new(),
                block_type_index: Vec::new(),
                groups: Vec::new(),
                header_len: 0,
            },
            blocks,
            block_offsets: vec![0; count],
            footer: Vec::new(),
            roots: vec![0],
        }
    }

    #[test]
    fn user_props_parse_billboard_and_z_mode() {
        let nif = nif(vec![
            Block::Node(fiesta_nif::Node {
                av: AvObject {
                    base: ObjectNet {
                        name: "node".to_string(),
                        extra_data: vec![1],
                        ..Default::default()
                    },
                    ..Default::default()
                },
                children: Vec::new(),
                effects: Vec::new(),
            }),
            Block::StringExtra(StringExtra {
                name: USER_PROP_BUFFER.to_string(),
                value: "\r\nbillboard\r\nbillboardUp\r\nzMode10\r\n".to_string(),
            }),
        ]);
        assert!(billboard_up(&nif, 0));
        assert_eq!(z_mode(&nif, 0), Some(10));
        let keys = extra_keys(&nif);
        assert!(keys.iter().any(|key| key.key == "billboardUp"));
        assert!(keys
            .iter()
            .any(|key| key.key == "zMode10" && key.class == ExtraClass::RenderState));
    }

    #[test]
    fn classification_is_stable_for_known_keys() {
        assert_eq!(classify_key("billboardUp"), ExtraClass::RenderState);
        assert_eq!(classify_key("zMode11"), ExtraClass::RenderState);
        assert_eq!(classify_key("NiBoneLOD#Bone#2#"), ExtraClass::Metadata);
        assert_eq!(classify_key("NiOptimizeKeep"), ExtraClass::Metadata);
        assert_eq!(classify_key("zMode00"), ExtraClass::Metadata);
        assert_eq!(classify_key("zMode10Mass"), ExtraClass::Metadata);
        assert_eq!(classify_key("Mass"), ExtraClass::Gameplay);
        assert_eq!(classify_key("Disable_Collisions"), ExtraClass::Gameplay);
        assert_eq!(classify_key("FaceLink"), ExtraClass::Metadata);
    }

    #[test]
    fn unregistered_keys_are_unknown_and_listed() {
        assert_eq!(classify_key("NotInTheRegistry_01"), ExtraClass::Unknown);
        assert_eq!(classify_key("D3DRS_ALPHABLENDENABLE"), ExtraClass::Metadata);
        assert_eq!(classify_key("AlphaBlendMapIndex"), ExtraClass::Metadata);
    }

    #[test]
    fn physics_props_consume_every_gameplay_key() {
        let nif = nif(vec![
            Block::Node(fiesta_nif::Node {
                av: AvObject {
                    base: ObjectNet {
                        name: "prop".to_string(),
                        extra_data: vec![1],
                        ..Default::default()
                    },
                    ..Default::default()
                },
                children: Vec::new(),
                effects: Vec::new(),
            }),
            Block::StringExtra(StringExtra {
                name: USER_PROP_BUFFER.to_string(),
                value: "Mass = 2.5\r\nEllasticity = 0.3\r\nFriction = 0.6\r\n\
                        Unyielding = 1\r\nPhantom = 0\r\nInactive = 0\r\n\
                        Disable_Collisions = 1\r\nSimulation_Geometry = 2\r\n\
                        Use_Display_Proxy = 0\r\nProxy_Geometry = <None>\r\n\
                        Display_Proxy = proxy.nif"
                    .to_string(),
            }),
        ]);
        let props = physics_props(&nif, 0);
        assert_eq!(props.mass, Some(2.5));
        assert_eq!(props.elasticity, Some(0.3));
        assert_eq!(props.friction, Some(0.6));
        assert_eq!(props.unyielding, Some(true));
        assert_eq!(props.phantom, Some(false));
        assert_eq!(props.inactive, Some(false));
        assert_eq!(props.disable_collisions, Some(true));
        assert_eq!(props.simulation_geometry, Some(2));
        assert_eq!(props.use_display_proxy, Some(false));
        assert_eq!(props.proxy_geometry, None);
        assert_eq!(props.display_proxy.as_deref(), Some("proxy.nif"));
    }

    #[test]
    fn real_character_exposes_authored_physics_props() {
        let Ok(root) = std::env::var("FIESTA_CLIENT_DIR") else {
            eprintln!("FIESTA_CLIENT_DIR unset: skipping physics fixture");
            return;
        };
        let path = std::path::PathBuf::from(root).join("reschar/Cleric-f/set023.nif");
        let Ok(data) = std::fs::read(&path) else {
            eprintln!("{} missing: skipping physics fixture", path.display());
            return;
        };
        let nif = fiesta_nif::parse(&data).expect("character fixture parses");
        let props = (0..nif.blocks.len())
            .map(|node| physics_props(&nif, node))
            .find(|props| props.mass.is_some())
            .expect("an authored physics prop");
        assert!(props.friction.is_some());
        assert!(props.elasticity.is_some());
        assert_eq!(props.disable_collisions, Some(false));
    }

    #[test]
    fn user_prop_filter_drops_shader_noise() {
        assert!(is_user_prop_key("billboardUp"));
        assert!(is_user_prop_key("zMode10"));
        assert!(is_user_prop_key("NiBoneLOD#Bone#2#"));
        assert!(!is_user_prop_key("//"));
        assert!(!is_user_prop_key("(1"));
        assert!(!is_user_prop_key("-r0.w,"));
        assert!(!is_user_prop_key("------------"));
    }

    #[test]
    fn toon_shader_and_marker_are_read_from_shape_properties() {
        let nif = nif(vec![
            Block::TriShape(fiesta_nif::TriGeom {
                av: AvObject {
                    base: ObjectNet {
                        name: "shape".to_string(),
                        extra_data: vec![1, 2],
                        ..Default::default()
                    },
                    ..Default::default()
                },
                data: -1,
                skin: -1,
                shader: None,
            }),
            Block::ShaderExtra(fiesta_nif::ShaderExtra {
                library: "NPTR_IS".to_string(),
                shader: "PTSEV2".to_string(),
                constants: Default::default(),
            }),
            Block::ToonExtra(fiesta_nif::ToonExtra),
        ]);
        assert!(has_toon_marker(&nif, 0));
        let extra = shader_extra(&nif, 0).expect("shader extra");
        assert_eq!(extra.library, "NPTR_IS");
        assert!(is_toon_shader(extra));
        assert!(!has_toon_marker(&nif, 1));
    }

    #[test]
    fn real_shader_and_toon_blocks_have_the_measured_layout() {
        let Ok(root) = std::env::var("FIESTA_CLIENT_DIR") else {
            eprintln!("FIESTA_CLIENT_DIR unset: skipping shader fixture");
            return;
        };
        let files = [
            "resitem/Female/Hat_Antler00.nif",
            "resitem/male/Hat_Antler00.nif",
            "reschar/MiniHouse/KingdomC00.nif",
        ];
        let mut shader_count = 0;
        let mut toon_count = 0;
        for relative in files {
            let path = std::path::PathBuf::from(&root).join(relative);
            let Ok(data) = std::fs::read(&path) else {
                eprintln!("{} missing: skipping shader fixture", path.display());
                continue;
            };
            let nif = fiesta_nif::parse(&data).expect("shader fixture parses");
            for block in &nif.blocks {
                match block {
                    Block::ShaderExtra(extra) => {
                        shader_count += 1;
                        assert_eq!(extra.library, "NPTR_IS");
                        assert_eq!(extra.shader, "PTSEV2");
                        assert_eq!(extra.constants.byte0, 1);
                        assert_eq!(extra.constants.word1, 1);
                        assert_eq!(extra.constants.word2, 0);
                        assert_eq!(extra.constants.word3, 0);
                        assert_eq!(extra.constants.byte4, 0);
                        assert_eq!(extra.constants.float5, 1.0);
                        assert_eq!(extra.constants.byte9, 1);
                        assert_eq!(extra.constants.byte10, 1);
                        assert_eq!(extra.constants.float11, 40.0);
                        assert_eq!(extra.constants.float12, 800.0);
                    }
                    Block::ToonExtra(_) => toon_count += 1,
                    _ => {}
                }
            }
        }
        assert_eq!(shader_count, 19, "measured shader-extra blocks");
        assert_eq!(toon_count, 19, "measured toon markers");
    }

    #[test]
    fn real_hat_shader_properties_are_attached_to_a_shape() {
        let Ok(root) = std::env::var("FIESTA_CLIENT_DIR") else {
            eprintln!("FIESTA_CLIENT_DIR unset: skipping shader attachment test");
            return;
        };
        let path = std::path::PathBuf::from(root)
            .join("resitem/Female/Hat_Antler00.nif");
        let Ok(data) = std::fs::read(&path) else {
            eprintln!("{} missing: skipping shader attachment test", path.display());
            return;
        };
        let nif = fiesta_nif::parse(&data).expect("hat fixture parses");
        let mut found = false;
        for (index, block) in nif.blocks.iter().enumerate() {
            let Block::TriStrips(geom) = block else {
                continue;
            };
            if !geom.av.base.name.contains("Hat_Antler00_L02:0") {
                continue;
            }
            found = true;
            assert!(shader_extra(&nif, index).is_some(), "shader property");
            assert!(has_toon_marker(&nif, index), "toon marker");
        }
        assert!(found, "hat shape found");
    }

    #[test]
    fn shader_extra_trace_lists_offsets_types_and_values() {
        let trace = shader_extra_trace(&nif(vec![Block::ShaderExtra(
            fiesta_nif::ShaderExtra {
                library: "NPTR_IS".to_string(),
                shader: "PTSEV2".to_string(),
                constants: fiesta_nif::ShaderConstants {
                    byte0: 1,
                    word1: 2,
                    word2: 3,
                    word3: 4,
                    byte4: 5,
                    float5: 1.5,
                    float6: 0.25,
                    word7: 0xCAFE,
                    float8: 8.0,
                    byte9: 9,
                    byte10: 10,
                    float11: 40.0,
                    float12: 800.0,
                },
            },
        )]));
        assert_eq!(trace.len(), 1);
        assert_eq!(trace[0].library, "NPTR_IS");
        assert_eq!(trace[0].shader, "PTSEV2");
        assert_eq!(trace[0].fields.len(), 13);
        let offsets: Vec<usize> = trace[0].fields.iter().map(|field| field.offset).collect();
        assert_eq!(offsets, vec![0, 1, 5, 9, 13, 14, 18, 22, 26, 30, 31, 32, 36]);
        assert_eq!(trace[0].fields[0].kind, "u8");
        assert_eq!(trace[0].fields[0].value, "1");
        assert_eq!(trace[0].fields[6].offset, 18);
        assert_eq!(trace[0].fields[6].kind, "f32");
        assert_eq!(trace[0].fields[6].value, "0.250000");
        assert_eq!(trace[0].fields[7].value, "0x0000CAFE");
        assert_eq!(trace[0].fields[12].offset, 36);
        assert_eq!(trace[0].fields[12].value, "800.000000");
    }

    #[test]
    fn real_hat_shader_extra_trace_has_all_constant_fields() {
        let Ok(root) = std::env::var("FIESTA_CLIENT_DIR") else {
            eprintln!("FIESTA_CLIENT_DIR unset: skipping shader trace");
            return;
        };
        let path = std::path::PathBuf::from(root)
            .join("resitem/Female/Hat_Antler00.nif");
        let Ok(data) = std::fs::read(&path) else {
            eprintln!("{} missing: skipping shader trace", path.display());
            return;
        };
        let nif = fiesta_nif::parse(&data).expect("hat fixture parses");
        let trace = shader_extra_trace(&nif);
        assert!(!trace.is_empty(), "hat has a shader extra");
        for entry in &trace {
            assert_eq!(entry.library, "NPTR_IS");
            assert_eq!(entry.shader, "PTSEV2");
            assert_eq!(entry.fields.len(), 13);
            assert_eq!(entry.fields[0].offset, 0);
            assert_eq!(entry.fields[12].offset, 36);
        }
    }
}
