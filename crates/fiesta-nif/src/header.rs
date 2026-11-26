use std::collections::BTreeMap;

use crate::NifError;
use crate::reader::Reader;

/// Little-endian Gamebryo 20.0.0.4, the version most Fiesta assets use.
pub const VERSION_20_0_0_4: u32 = 0x1400_0004;

/// Legacy NetImmerse headers used by older Fiesta props. The version field
/// uses the same encoding as 20.x, but the header fields are 16-bit.
pub const VERSION_10_1_0_0: u32 = 0x0A01_0000;
pub const VERSION_10_2_0_0: u32 = 0x0A02_0000;

/// Fiesta's 20.0.0.4 header has no block size table (20.2.0.5+) and no string
/// table (20.1.0.1+). It ends with the group list, then block bodies follow.
/// Strings inside blocks are inline length-prefixed strings.
#[derive(Debug, Clone)]
pub struct NifHeader {
    pub magic: String,
    pub version: u32,
    pub legacy: bool,
    pub legacy_101: bool,
    pub endian: u8,
    pub user_version: u32,
    pub num_blocks: u32,
    pub block_types: Vec<String>,
    pub block_type_index: Vec<u16>,
    pub groups: Vec<u32>,
    /// Offset where the first block body starts.
    pub header_len: usize,
}

impl NifHeader {
    pub fn version_text(&self) -> String {
        version_text(self.version)
    }

    pub fn type_name(&self, block: usize) -> Option<&str> {
        let index = *self.block_type_index.get(block)? as usize;
        self.block_types.get(index).map(String::as_str)
    }

    pub fn type_histogram(&self) -> BTreeMap<&str, usize> {
        let mut map = BTreeMap::new();
        for &index in &self.block_type_index {
            let name = self
                .block_types
                .get(index as usize)
                .map(String::as_str)
                .unwrap_or("<bad index>");
            *map.entry(name).or_insert(0) += 1;
        }
        map
    }
}

pub fn parse_header(data: &[u8]) -> Result<NifHeader, NifError> {
    let mut reader = Reader::new(data);

    let magic = reader.line(80)?.trim_end_matches('\r').to_string();
    if !magic.starts_with("Gamebryo File Format, Version ")
        && !magic.starts_with("NetImmerse File Format, Version ")
    {
        return Err(NifError::BadMagic(magic));
    }
    let version_str = magic
        .rsplit("Version ")
        .next()
        .unwrap_or_default()
        .trim()
        .to_string();
    let header_version = parse_version(&version_str)
        .ok_or_else(|| NifError::InvalidVersionString(version_str.clone()))?;

    let version = reader.u32()?;
    if version != header_version {
        return Err(NifError::VersionMismatch {
            header: header_version,
            binary: version,
        });
    }
    let legacy = match version {
        VERSION_20_0_0_4 => false,
        VERSION_10_1_0_0 | VERSION_10_2_0_0 => true,
        _ => return Err(NifError::UnsupportedVersion(version)),
    };
    let legacy_101 = version == VERSION_10_1_0_0;

    let endian = if legacy {
        let endian = reader.u16()?;
        if endian > 1 {
            return Err(NifError::BigEndian);
        }
        endian as u8
    } else {
        let endian = reader.u8()?;
        if endian != 1 {
            return Err(NifError::BigEndian);
        }
        endian
    };

    let (user_version, num_blocks, num_block_types) = if legacy {
        let user_version = reader.u16()? as u32;
        let num_blocks = reader.u16()? as u32;
        let _unknown = reader.u16()?;
        let num_block_types = reader.u16()?;
        (user_version, num_blocks, num_block_types)
    } else {
        let user_version = reader.u32()?;
        let num_blocks = reader.u32()?;
        let num_block_types = reader.u16()?;
        (user_version, num_blocks, num_block_types)
    };

    if num_blocks > 2_000_000 {
        return Err(NifError::TooManyBlocks(num_blocks));
    }
    if num_block_types == 0 || num_block_types > 4096 {
        return Err(NifError::TooManyBlockTypes(num_block_types));
    }

    let mut block_types = Vec::with_capacity(num_block_types as usize);
    for _ in 0..num_block_types {
        block_types.push(reader.string()?);
    }

    let mut block_type_index = Vec::with_capacity(num_blocks as usize);
    for _ in 0..num_blocks {
        let index = reader.u16()?;
        if index >= num_block_types {
            return Err(NifError::BlockTypeIndexOutOfRange {
                index,
                types: num_block_types,
            });
        }
        block_type_index.push(index);
    }

    let num_groups = reader.u32()?;
    if num_groups > 100_000 {
        return Err(NifError::TooManyGroups(num_groups));
    }
    let mut groups = Vec::with_capacity(num_groups as usize);
    for _ in 0..num_groups {
        groups.push(reader.u32()?);
    }

    if legacy_101 {
        // 10.1.0.0 carries one extra u32 after the group list.
        let _unknown = reader.u32()?;
    }
    let header_len = reader.pos();

    Ok(NifHeader {
        magic,
        version,
        legacy,
        legacy_101,
        endian,
        user_version,
        num_blocks,
        block_types,
        block_type_index,
        groups,
        header_len,
    })
}

fn parse_version(text: &str) -> Option<u32> {
    let mut parts = text.split('.');
    let major: u32 = parts.next()?.parse().ok()?;
    let minor: u32 = parts.next()?.parse().ok()?;
    let patch: u32 = parts.next()?.parse().ok()?;
    let build: u32 = parts.next()?.parse().ok()?;
    if parts.next().is_some() || major > 255 || minor > 255 || patch > 255 || build > 255 {
        return None;
    }
    Some((major << 24) | (minor << 16) | (patch << 8) | build)
}

pub fn version_text(version: u32) -> String {
    format!(
        "{}.{}.{}.{}",
        (version >> 24) & 0xff,
        (version >> 16) & 0xff,
        (version >> 8) & 0xff,
        version & 0xff
    )
}
