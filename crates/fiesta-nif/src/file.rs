use crate::NifError;
use crate::blocks::{self, Block};
use crate::header::{self, NifHeader};
use crate::reader::Reader;
use fiesta_core::{BlockAudit, BlockDisposition, Disposition, ReasonId};

/// Typical Fiesta trailer: one root, block 0. The trailer is actually
/// variable: `u32 num_roots` followed by `num_roots` little-endian `i32`
/// block references. Character sets declare four roots (scene root plus
/// three `NiCamera` blocks), so a fixed 8-byte check rejects them (D0058).
pub const FOOTER: [u8; 8] = [1, 0, 0, 0, 0, 0, 0, 0];

#[derive(Debug, Clone)]
pub struct Nif {
    pub header: NifHeader,
    pub blocks: Vec<Block>,
    /// Byte offset of each block body, for diagnostics.
    pub block_offsets: Vec<usize>,
    /// Raw trailer bytes, including the root count and all root references.
    pub footer: Vec<u8>,
    /// Roots parsed from the trailer, in declaration order.
    pub roots: Vec<i32>,
}

pub fn parse(data: &[u8]) -> Result<Nif, NifError> {
    parse_impl(data, false, None).map(|(nif, _)| nif)
}

/// Same as [`parse`], but prints each block boundary to stderr.
pub fn parse_traced(data: &[u8]) -> Result<Nif, NifError> {
    parse_impl(data, true, None).map(|(nif, _)| nif)
}

/// Parse and account for every block (D0088). The audit is validated before
/// it is returned, so a caller cannot silently receive a partial count.
pub fn parse_with_audit(data: &[u8], name: &str) -> Result<(Nif, BlockAudit), NifError> {
    let (nif, audit) = parse_impl(data, false, Some(name))?;
    Ok((nif, audit.expect("audit requested above")))
}

/// Classification used by the corpus sweep. This function never fails: an
/// error is itself an accounted disposition.
pub fn audit_nif(data: &[u8], name: &str) -> (Disposition, Option<BlockAudit>) {
    match parse_with_audit(data, name) {
        Ok((_, audit)) => (Disposition::Parsed, Some(audit)),
        Err(err) => (
            Disposition::Rejected {
                reason: reason_for_error(&err, data.len()),
            },
            None,
        ),
    }
}

fn reason_for_error(err: &NifError, data_len: usize) -> ReasonId {
    match err {
        NifError::UnsupportedBlock { .. } => ReasonId::NifUnsupportedBlock,
        NifError::UnsupportedVersion(_) => ReasonId::NifUnsupportedVersion,
        NifError::InvalidString => ReasonId::NifInvalidString,
        // A billion-byte string length is a desync from an earlier block,
        // not an encoding problem. The root cause is not attributed here.
        NifError::StringTooLong(_) => ReasonId::NifStringLengthDesync,
        NifError::TooManyItems(_) | NifError::NoValidLayout => ReasonId::NifDesync,
        NifError::LegacyFooterExtraField { .. } => ReasonId::NifBrokenBody,
        NifError::Eof { .. } => ReasonId::NifTruncated,
        NifError::BadMagic(_)
        | NifError::HeaderLineTooLong(_)
        | NifError::InvalidVersionString(_)
            if data_len < 64 =>
        {
            ReasonId::NifTruncated
        }
        _ => ReasonId::NifBrokenBody,
    }
}

/// Fields consumed by the parser but not interpreted. They are documented
/// here instead of being thrown away with `let _ = reader.…`. The list is
/// measured from the block bodies and tied to the owning block type.
pub fn documented_fields(type_name: &str, legacy: bool, legacy_101: bool) -> &'static [&'static str] {
    match type_name {
        "NiMeshPSysData" => &[
            "default_pool_size",
            "fill_pools_on_load",
            "generation[]",
            "particle_meshes",
        ],
        "NiPSysSphereEmitter" => &["radius"],
        "NiPSysCylinderEmitter" => &["radius", "height"],
        "NiPSysSphericalCollider" => &["radius"],
        "NiTexturingProperty" if legacy => &["ps2_l", "ps2_k"],
        "NiPixelData" => &["fast_compare[8]", "unknown_channel_kind"],
        "NiKeyframeData" if legacy_101 => &["rotation_order"],
        "NiTriShapeData" | "NiTriStripsData" => &["keep_flags", "compress_flags"],
        _ => &[],
    }
}

fn parse_impl(
    data: &[u8],
    trace: bool,
    audit_name: Option<&str>,
) -> Result<(Nif, Option<BlockAudit>), NifError> {
    let header = header::parse_header(data)?;
    parse_body(data, trace, audit_name, &header, None)
}

fn parse_body(
    data: &[u8],
    trace: bool,
    audit_name: Option<&str>,
    header: &NifHeader,
    geometry_101_group_id: Option<bool>,
) -> Result<(Nif, Option<BlockAudit>), NifError> {
    let mut audit = audit_name.map(|name| BlockAudit::new(name, header.num_blocks as usize));
    if let Some(audit) = audit.as_mut() {
        if header.legacy {
            audit.record_field(usize::MAX, "header_unknown_u16");
        }
        if header.legacy_101 {
            audit.record_field(usize::MAX, "header_unknown_u32");
        }
    }

    let mut reader = Reader::new(data);
    reader.legacy_101 = header.legacy_101;
    reader.geometry_101_group_id = geometry_101_group_id;
    reader.seek(header.header_len)?;

    let count = header.num_blocks as usize;
    let mut blocks = Vec::with_capacity(count);
    let mut block_offsets = Vec::with_capacity(count);

    for index in 0..count {
        let type_name = header.type_name(index).unwrap_or("<bad>");
        let invalid_strings_before = reader.invalid_strings;
        let start = reader.pos();
        block_offsets.push(start);
        if trace {
            eprintln!("[{index}] {type_name} @ {start}");
        }

        match blocks::parse_block(
            &mut reader,
            index as u32,
            type_name,
            header.legacy,
            header.legacy_101,
            header.legacy && !header.legacy_101,
        ) {
            Ok(block) => {
                if trace {
                    eprintln!("      end {}", reader.pos());
                }
                if let Some(audit) = audit.as_mut() {
                    let disposition = if matches!(block, Block::Opaque(..)) {
                        // Proprietary Fiesta blocks are kept as raw bytes
                        // because their schema is not public.
                        BlockDisposition::Documented {
                            reason: ReasonId::NifUndocumentedField,
                        }
                    } else {
                        // A typed block is evaluated even when one of its
                        // fields is only documented. NiCamera is evaluated by
                        // the scene camera; a CP949 string is a field-level
                        // gap, not a block-level gap.
                        BlockDisposition::Evaluated
                    };
                    audit.record(index, type_name, disposition);
                    if reader.invalid_strings > invalid_strings_before {
                        audit.record_field(index, "string_non_utf8");
                    }
                    for field in documented_fields(type_name, header.legacy, header.legacy_101) {
                        audit.record_field(index, *field);
                    }
                }
                blocks.push(block);

                if header.legacy_101 && index + 1 < count {
                    // 10.1 stores one u32 separator between block bodies.
                    // Reference pairs are written contiguously without it,
                    // and NiTextureEffect has no trailing separator at all.
                    // Measured across the 848-file Shine 2005 corpus.
                    let next = header.type_name(index + 1);
                    let data_pair = matches!(
                        (type_name, next),
                        (
                            "NiTriShape" | "NiTriStrips",
                            Some("NiTriShapeData" | "NiTriStripsData")
                        ) | (
                            "NiSourceTexture" | "NiSourceCubeMap",
                            Some("NiPixelData" | "NiImage")
                        ) | (
                            "NiParticleSystem" | "NiMeshParticleSystem",
                            Some("NiPSysEmitterCtlr")
                        )
                    ) || type_name == "NiTextureEffect";
                    if !data_pair {
                        reader.u32()?;
                    }
                }
            }
            Err(err) => {
                if trace {
                    eprintln!("      failed at {}: {err}", reader.pos());
                }
                return Err(err);
            }
        }
    }

    let footer = &data[reader.pos()..];
    let roots = parse_footer(footer, reader.pos(), header.legacy_101, count)?;

    if let Some(audit) = audit.as_mut() {
        audit
            .validate()
            .expect("block audit must account for every block");
    }

    Ok((
        Nif {
            header: header.clone(),
            blocks,
            block_offsets,
            footer: footer.to_vec(),
            roots,
        },
        audit,
    ))
}

/// Parses the trailer. Besides the common `num_roots + roots` layout this
/// accepts the measured legacy empty-root variant (`[0, 0, 0, 0]`) and the
/// 10.1 extra-field variant (one leading 4-byte field before the root count).
fn parse_footer(
    footer: &[u8],
    offset: usize,
    legacy_101: bool,
    block_count: usize,
) -> Result<Vec<i32>, NifError> {
    if footer.len() < 4 {
        return Err(NifError::BadFooter(footer.to_vec()));
    }
    let normal_count = u32::from_le_bytes(footer[..4].try_into().unwrap()) as usize;
    if normal_count <= 1024 && footer.len() == 4 + normal_count * 4 {
        return parse_roots(&footer[4..], block_count, footer);
    }
    if legacy_101 {
        // A 4-byte field before the root count. Decode it only when the
        // following count and length are consistent.
        if footer.len() >= 8 {
            let extra_count = u32::from_le_bytes(footer[4..8].try_into().unwrap()) as usize;
            if extra_count <= 1024 && footer.len() == 8 + extra_count * 4 {
                return parse_roots(&footer[8..], block_count, footer);
            }
        }
        if footer.len() > 8 && footer[..4] == 1.0f32.to_le_bytes() {
            return Err(NifError::LegacyFooterExtraField {
                offset,
                bytes: footer.to_vec(),
            });
        }
    }
    Err(NifError::BadFooter(footer.to_vec()))
}

fn parse_roots(roots: &[u8], block_count: usize, footer: &[u8]) -> Result<Vec<i32>, NifError> {
    let mut out = Vec::with_capacity(roots.len() / 4);
    for chunk in roots.chunks_exact(4) {
        let root = i32::from_le_bytes(chunk.try_into().unwrap());
        if root < 0 || root as usize >= block_count {
            return Err(NifError::BadFooter(footer.to_vec()));
        }
        out.push(root);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn audit_nif_on_empty_data_is_rejected_as_truncated() {
        let (disposition, audit) = audit_nif(&[], "empty.nif");
        assert_eq!(
            disposition,
            Disposition::Rejected {
                reason: ReasonId::NifTruncated
            }
        );
        assert!(audit.is_none());
    }

    #[test]
    fn reason_mapping_covers_the_known_error_classes() {
        assert_eq!(
            reason_for_error(
                &NifError::UnsupportedBlock {
                    index: 1,
                    type_name: "X".into(),
                    offset: 0,
                },
                128
            ),
            ReasonId::NifUnsupportedBlock
        );
        assert_eq!(
            reason_for_error(&NifError::UnsupportedVersion(0), 128),
            ReasonId::NifUnsupportedVersion
        );
        assert_eq!(
            reason_for_error(&NifError::InvalidString, 128),
            ReasonId::NifInvalidString
        );
        assert_eq!(
            reason_for_error(
                &NifError::Eof {
                    wanted: 1,
                    at: 0,
                    len: 0
                },
                128
            ),
            ReasonId::NifTruncated
        );
        assert_eq!(
            reason_for_error(&NifError::StringTooLong(1_869_182_057), 128),
            ReasonId::NifStringLengthDesync
        );
        assert_eq!(
            reason_for_error(&NifError::TooManyItems(0x80000000), 128),
            ReasonId::NifDesync
        );
        assert_eq!(
            reason_for_error(&NifError::BadFooter(vec![]), 128),
            ReasonId::NifBrokenBody
        );
    }

    #[test]
    fn documented_fields_match_the_measured_block_bodies() {
        assert_eq!(
            documented_fields("NiMeshPSysData", false, false).len(),
            4
        );
        assert_eq!(
            documented_fields("NiPSysCylinderEmitter", false, false),
            &["radius", "height"]
        );
        assert!(documented_fields("NiTexturingProperty", false, false).is_empty());
        assert_eq!(
            documented_fields("NiTexturingProperty", true, false),
            &["ps2_l", "ps2_k"]
        );
        assert_eq!(
            documented_fields("NiKeyframeData", false, true),
            &["rotation_order"]
        );
    }

    #[test]
    fn empty_legacy_root_list_is_accepted() {
        let roots = parse_footer(&[0, 0, 0, 0], 0, true, 12).expect("empty roots");
        assert!(roots.is_empty());
    }

    #[test]
    fn legacy_extra_field_root_list_is_decoded() {
        let mut footer = Vec::new();
        footer.extend_from_slice(&1.0f32.to_le_bytes());
        footer.extend_from_slice(&1u32.to_le_bytes());
        footer.extend_from_slice(&0i32.to_le_bytes());
        let roots = parse_footer(&footer, 100, true, 1).expect("extra field + roots");
        assert_eq!(roots, vec![0]);
    }

    #[test]
    fn measured_legacy_extra_field_is_a_typed_residual() {
        let mut footer = Vec::new();
        footer.extend_from_slice(&1.0f32.to_le_bytes());
        footer.extend_from_slice(&0u32.to_le_bytes());
        footer.extend_from_slice(&0u32.to_le_bytes());
        match parse_footer(&footer, 350_637, true, 12) {
            Err(NifError::LegacyFooterExtraField { offset, bytes }) => {
                assert_eq!(offset, 350_637);
                assert_eq!(bytes, footer);
            }
            other => panic!("expected typed legacy footer, got {other:?}"),
        }
    }

    #[test]
    fn normal_root_list_and_invalid_roots_are_checked() {
        let mut footer = Vec::new();
        footer.extend_from_slice(&1u32.to_le_bytes());
        footer.extend_from_slice(&0i32.to_le_bytes());
        assert_eq!(
            parse_footer(&footer, 0, false, 1).expect("normal root"),
            vec![0]
        );

        let mut bad = Vec::new();
        bad.extend_from_slice(&1u32.to_le_bytes());
        bad.extend_from_slice(&9i32.to_le_bytes());
        assert_eq!(
            parse_footer(&bad, 0, false, 1),
            Err(NifError::BadFooter(bad))
        );
    }

    #[test]
    fn shine_2005_fence_parses_whole_file() {
        let Ok(root) = std::env::var("FIESTA_SHINE2005_DIR") else {
            eprintln!("FIESTA_SHINE2005_DIR unset: skipping Shine 2005 fixture");
            return;
        };
        let path =
            std::path::Path::new(&root).join("resmap/nifs/EldCem01/Fence_Wood_1.nif");
        let Ok(data) = std::fs::read(&path) else {
            eprintln!("{} missing: skipping Shine 2005 fixture", path.display());
            return;
        };
        let nif = parse(&data).expect("EldCem01 NIF parses");
        assert_eq!(nif.roots, vec![0]);
        assert_eq!(nif.blocks.len(), 24);
    }

    #[test]
    fn shine_2005_float_data_and_texture_controller_parse() {
        let Ok(root) = std::env::var("FIESTA_SHINE2005_DIR") else {
            eprintln!("FIESTA_SHINE2005_DIR unset: skipping Shine 2005 fixture");
            return;
        };
        let path = std::path::Path::new(&root).join("resmap/nifs/Common/MapLinkGate.nif");
        let Ok(data) = std::fs::read(&path) else {
            eprintln!("{} missing: skipping Shine 2005 fixture", path.display());
            return;
        };
        let nif = parse(&data).expect("10.1 NiFloatData/texture controller parses");
        assert_eq!(nif.blocks.len(), 147);
    }

    #[test]
    fn shine_2005_fog_parses_with_geometry_fallback() {
        let Ok(root) = std::env::var("FIESTA_SHINE2005_DIR") else {
            eprintln!("FIESTA_SHINE2005_DIR unset: skipping Shine 2005 fixture");
            return;
        };
        let path = std::path::Path::new(&root).join("resmap/field/RouVal01/DarkVallyFog.nif");
        let Ok(data) = std::fs::read(&path) else {
            eprintln!("{} missing: skipping Shine 2005 fixture", path.display());
            return;
        };
        let nif = parse(&data).expect("10.1 no-group geometry parses");
        assert_eq!(nif.blocks.len(), 12);
    }

    #[test]
    fn shine_2005_waterfall_parses_whole_file_and_all_emitter_data() {
        let Ok(root) = std::env::var("FIESTA_SHINE2005_DIR") else {
            eprintln!("FIESTA_SHINE2005_DIR unset: skipping Shine 2005 fixture");
            return;
        };
        let path =
            std::path::Path::new(&root).join("resmap/field/RouVal01/DarkVallyWaterFall.nif");
        let Ok(data) = std::fs::read(&path) else {
            eprintln!("{} missing: skipping Shine 2005 fixture", path.display());
            return;
        };
        let nif = parse(&data).expect("10.1 waterfall parses to the footer");
        assert_eq!(nif.blocks.len(), 303);
        assert_eq!(nif.roots, vec![0]);
        let emitter_data = nif
            .blocks
            .iter()
            .filter(|block| matches!(block, Block::PSysEmitterCtlrData(_)))
            .count();
        assert_eq!(emitter_data, 6);
    }

    #[test]
    fn shine_2005_water_road_parses_whole_file() {
        let Ok(root) = std::env::var("FIESTA_SHINE2005_DIR") else {
            eprintln!("FIESTA_SHINE2005_DIR unset: skipping Shine 2005 fixture");
            return;
        };
        let path =
            std::path::Path::new(&root).join("resmap/field/RouVal01/DarkVallyWaterRoad.nif");
        let Ok(data) = std::fs::read(&path) else {
            eprintln!("{} missing: skipping Shine 2005 fixture", path.display());
            return;
        };
        let nif = parse(&data).expect("10.1 water road parses to the footer");
        assert_eq!(nif.blocks.len(), 79);
        assert_eq!(nif.roots, vec![0]);
    }

    #[test]
    fn shine_2005_temple_keyframe_files_parse_whole_file() {
        let Ok(root) = std::env::var("FIESTA_SHINE2005_DIR") else {
            eprintln!("FIESTA_SHINE2005_DIR unset: skipping Shine 2005 fixture");
            return;
        };
        for (name, blocks) in [
            ("RouTempDn011.nif", 1709),
            ("RouTempDn01_ori0.nif", 1122),
        ] {
            let path = std::path::Path::new(&root)
                .join("resmap/field/RouTemDn01")
                .join(name);
            let Ok(data) = std::fs::read(&path) else {
                eprintln!("{} missing: skipping Shine 2005 fixture", path.display());
                continue;
            };
            let nif = parse(&data).expect("10.1 temple keyframe file parses");
            assert_eq!(nif.blocks.len(), blocks, "{name}");
            assert_eq!(nif.roots, vec![0], "{name}");
        }
    }
}
