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
            header.type_name(index + 1),
        ) {
            Ok(block) => {
                if trace {
                    eprintln!("      end {}", reader.pos());
                }
                if let Some(audit) = audit.as_mut() {
                    let disposition = if type_name == "NiCamera"
                        || matches!(block, Block::Opaque(..))
                    {
                        // NiCamera fields are parsed but never evaluated
                        // (D0058). Proprietary Fiesta blocks are kept as raw
                        // bytes because their schema is not public.
                        BlockDisposition::Documented {
                            reason: ReasonId::NifUndocumentedField,
                        }
                    } else if reader.invalid_strings > invalid_strings_before {
                        // Fiesta stores some names as CP949. Bytes are kept
                        // lossily, the gap is documented, never hidden (F0-R1).
                        BlockDisposition::Documented {
                            reason: ReasonId::NifInvalidString,
                        }
                    } else {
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
    if footer.len() < 4 {
        return Err(NifError::BadFooter(footer.to_vec()));
    }
    let num_roots = u32::from_le_bytes(footer[..4].try_into().unwrap()) as usize;
    if num_roots == 0 || num_roots > 1024 || footer.len() != 4 + num_roots * 4 {
        return Err(NifError::BadFooter(footer.to_vec()));
    }

    let mut roots = Vec::with_capacity(num_roots);
    for chunk in footer[4..].chunks_exact(4) {
        let root = i32::from_le_bytes(chunk.try_into().unwrap());
        if root < 0 || root as usize >= count {
            return Err(NifError::BadFooter(footer.to_vec()));
        }
        roots.push(root);
    }

    if let Some(audit) = audit.as_mut() {
        audit
            .validate()
            .expect("block audit must account for every block");
    }

    Ok((
        Nif {
            header,
            blocks,
            block_offsets,
            footer: footer.to_vec(),
            roots,
        },
        audit,
    ))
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
}
