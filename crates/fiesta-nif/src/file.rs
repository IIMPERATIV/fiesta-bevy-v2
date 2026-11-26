use crate::NifError;
use crate::blocks::{self, Block};
use crate::header::{self, NifHeader};
use crate::reader::Reader;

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
    parse_impl(data, false)
}

/// Same as [`parse`], but prints each block boundary to stderr.
pub fn parse_traced(data: &[u8]) -> Result<Nif, NifError> {
    parse_impl(data, true)
}

fn parse_impl(data: &[u8], trace: bool) -> Result<Nif, NifError> {
    let header = header::parse_header(data)?;

    let mut reader = Reader::new(data);
    reader.legacy_101 = header.legacy_101;
    reader.seek(header.header_len)?;

    let count = header.num_blocks as usize;
    let mut blocks = Vec::with_capacity(count);
    let mut block_offsets = Vec::with_capacity(count);

    for index in 0..count {
        let type_name = header.type_name(index).unwrap_or("<bad>");
        block_offsets.push(reader.pos());
        if trace {
            eprintln!("[{index}] {type_name} @ {}", reader.pos());
        }
        match blocks::parse_block(
            &mut reader,
            index as u32,
            type_name,
            header.legacy,
            header.legacy_101,
        ) {
            Ok(block) => {
                if trace {
                    eprintln!("      end {}", reader.pos());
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

    Ok(Nif {
        header,
        blocks,
        block_offsets,
        footer: footer.to_vec(),
        roots,
    })
}
