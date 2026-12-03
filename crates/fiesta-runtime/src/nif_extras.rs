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

/// Parsed user-property lines of one node.
pub fn user_props(nif: &Nif, node: usize) -> Vec<String> {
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
        for token in extra.value.split_whitespace() {
            let token = token.trim();
            if !token.is_empty() {
                props.push(token.to_string());
            }
        }
    }
    props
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

pub fn classify_key(key: &str) -> ExtraClass {
    if key.starts_with("zMode") {
        ExtraClass::RenderState
    } else if key == "billboard" || key == "billboardUp" {
        ExtraClass::RenderState
    } else if key.starts_with("NiBoneLOD#") {
        ExtraClass::Animation
    } else if key == "NiOptimizeKeep" || key.starts_with("NiStringED") || key == "UserPropBuffer" {
        ExtraClass::Metadata
    } else if key.starts_with("NiLookAt") || key.starts_with("NiPSys") || key.starts_with("NiLight")
    {
        ExtraClass::Animation
    } else {
        ExtraClass::Gameplay
    }
}

/// Every extra-data key in one NIF, including `UserPropBuffer` lines.
pub fn extra_keys(nif: &Nif) -> Vec<ExtraKey> {
    let mut out = Vec::new();
    for (index, block) in nif.blocks.iter().enumerate() {
        let mut push = |key: String, source: ExtraSource| {
            out.push(ExtraKey {
                class: classify_key(&key),
                key,
                source,
            });
        };
        match block {
            Block::StringExtra(extra) => {
                if extra.name == USER_PROP_BUFFER {
                    for token in extra.value.split_whitespace() {
                        push(token.to_string(), ExtraSource::String);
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
        assert_eq!(classify_key("NiBoneLOD#Bone#2#"), ExtraClass::Animation);
        assert_eq!(classify_key("NiOptimizeKeep"), ExtraClass::Metadata);
        assert_eq!(classify_key("FaceLink"), ExtraClass::Gameplay);
    }
}
