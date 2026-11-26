use crate::NifError;
use crate::blocks::{self, Block};
use crate::header::{self, NifHeader};
use crate::reader::Reader;

/// Every Fiesta NIF ends with this 8-byte trailer.
pub const FOOTER: [u8; 8] = [1, 0, 0, 0, 0, 0, 0, 0];

#[derive(Debug, Clone)]
pub struct Nif {
    pub header: NifHeader,
    pub blocks: Vec<Block>,
    /// Byte offset of each block body, for diagnostics.
    pub block_offsets: Vec<usize>,
    pub footer: [u8; 8],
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

    let expected = data.len().saturating_sub(FOOTER.len());
    if reader.pos() != expected {
        return Err(NifError::BlockEndMismatch {
            at: reader.pos(),
            expected,
        });
    }

    let footer: [u8; 8] = data[expected..]
        .try_into()
        .map_err(|_| NifError::BadFooter([0; 8]))?;
    if footer != FOOTER {
        return Err(NifError::BadFooter(footer));
    }

    Ok(Nif {
        header,
        blocks,
        block_offsets,
        footer,
    })
}
