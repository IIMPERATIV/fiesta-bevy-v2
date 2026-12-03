//! Miles Sound System provider reader (`miles\*.m3d|*.asi|*.flt`).
//!
//! These nine files are not audio archives: each is a Win32 PE with exactly
//! one export, `_RIB_Main@8`, the Miles RIB entry point (M8.1 2.3/2.4). The
//! provider kind comes from the authored extension; the service and
//! description strings inside the file are recorded as evidence.

use std::path::Path;

use crate::error::AudioError;
use crate::{AudioCodec, SoundContainer, SoundKind};

/// Authored provider kind. D4: taken from the `.m3d`/`.asi`/`.flt` extension.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MilesProviderKind {
    M3d,
    Asi,
    Flt,
}

impl MilesProviderKind {
    /// Provider kind from the authored file extension (D4).
    pub fn from_path(path: &Path) -> Option<Self> {
        match path
            .extension()
            .and_then(|ext| ext.to_str())?
            .to_ascii_lowercase()
            .as_str()
        {
            "m3d" => Some(Self::M3d),
            "asi" => Some(Self::Asi),
            "flt" => Some(Self::Flt),
            _ => None,
        }
    }
}

/// Literal provider markers measured from the shipped PE containers. Matched
/// against the printable strings inside the PE; never matched case-insensitively.
const SERVICE_MARKERS: &[&str] = &[
    "MSS 3D audio services",
    "MSS pipeline filter",
    "ASI codec",
    "M3D_set_provider_preference",
    "PROVIDER_query_attribute",
    "Miles Sound System",
    "Voxware MetaVoice",
    "DirectSound3D",
    "IDirectSound3DBuffer",
    "EAX property set",
    "A3D technology interface",
    "A3D 2 library",
    "RSX 3D Audio",
    "Miles Fast 2D Positional Audio",
    "MSS MPEG Layer 3 Audio Decoder",
    "ForceDirectSound",
];

/// Description markers in file order: the first printable string containing
/// one of these is the provider description. The specific `DirectSound3D`
/// strings are listed; a bare `DirectSound3D` marker would match the error
/// text "Could not obtain IDirectSound3DBuffer interface".
const DESCRIPTION_MARKERS: &[&str] = &[
    "A3D technology interface",
    "Miles Fast 2D Positional Audio",
    "MSS MPEG Layer 3 Audio Decoder",
    "Voxware MetaVoice",
    "RAD Game Tools RSX 3D Audio",
    "DirectSound3D 7+",
    "DirectSound3D Software Emulation",
    "DirectSound3D Hardware Support",
    "MSS pipeline filter",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MilesFile {
    pub kind: MilesProviderKind,
    /// Export names from the PE export directory; expected `["_RIB_Main@8"]`.
    pub exports: Vec<String>,
    /// MSS service markers found in the file strings.
    pub services: Vec<String>,
    /// Provider description string, e.g. "Miles Fast 2D Positional Audio".
    pub description: Option<String>,
}

impl SoundContainer for MilesFile {
    fn kind(&self) -> SoundKind {
        SoundKind::Miles(self.kind)
    }

    fn codec(&self) -> AudioCodec {
        AudioCodec::Unknown { format_tag: 0 }
    }
}

/// Read the PE export directory and the MSS provider strings.
///
/// The signature carries no path, so the kind is derived from the service
/// markers here; `scan_miles` and `sounddump` overwrite it with the authored
/// extension via [`MilesProviderKind::from_path`] (D4).
pub fn parse_miles_pe(data: &[u8]) -> Result<MilesFile, AudioError> {
    if data.len() < 0x40 || &data[0..2] != b"MZ" {
        return Err(AudioError::BadPe {
            reason: "missing MZ signature",
        });
    }
    let pe = u32_at(data, 0x3C).ok_or(AudioError::BadPe {
        reason: "missing DOS header",
    })? as usize;
    if pe + 24 > data.len() {
        return Err(AudioError::BadPe {
            reason: "truncated PE header",
        });
    }
    if &data[pe..pe + 4] != b"PE\0\0" {
        return Err(AudioError::BadPe {
            reason: "missing PE signature",
        });
    }
    let sections = u16_at(data, pe + 6).ok_or(AudioError::BadPe {
        reason: "truncated COFF header",
    })? as usize;
    let optional_size = u16_at(data, pe + 20).ok_or(AudioError::BadPe {
        reason: "truncated COFF header",
    })? as usize;
    let optional = pe + 24;
    let magic = u16_at(data, optional).ok_or(AudioError::BadPe {
        reason: "truncated optional header",
    })?;
    let export_dir = match magic {
        0x10B => optional + 96,
        0x20B => optional + 112,
        _ => {
            return Err(AudioError::BadPe {
                reason: "unknown optional header magic",
            })
        }
    };
    let export_rva = u32_at(data, export_dir).ok_or(AudioError::BadPe {
        reason: "truncated data directory",
    })?;
    let section_table = optional + optional_size;

    let mut exports = Vec::new();
    if export_rva != 0 {
        let export_offset = rva_to_offset(data, section_table, sections, export_rva).ok_or(
            AudioError::BadPe {
                reason: "export directory outside sections",
            },
        )?;
        let name_count = u32_at(data, export_offset + 24).ok_or(AudioError::BadPe {
            reason: "truncated export directory",
        })? as usize;
        if name_count > 4096 {
            return Err(AudioError::BadPe {
                reason: "implausible export count",
            });
        }
        let names_rva = u32_at(data, export_offset + 32).ok_or(AudioError::BadPe {
            reason: "truncated export directory",
        })?;
        if name_count > 0 {
            let names_offset =
                rva_to_offset(data, section_table, sections, names_rva).ok_or(
                    AudioError::BadPe {
                        reason: "export names outside sections",
                    },
                )?;
            for index in 0..name_count {
                let name_rva = u32_at(data, names_offset + index * 4).ok_or(AudioError::BadPe {
                    reason: "truncated export name table",
                })?;
                let name_offset = rva_to_offset(data, section_table, sections, name_rva)
                    .ok_or(AudioError::BadPe {
                        reason: "export name outside sections",
                    })?;
                exports.push(read_c_string(data, name_offset));
            }
        }
    }

    let strings = ascii_strings(data);
    let services: Vec<String> = SERVICE_MARKERS
        .iter()
        .filter(|marker| strings.iter().any(|text| text.contains(*marker)))
        .map(|marker| (*marker).to_string())
        .collect();
    let description = strings
        .iter()
        .find(|text| DESCRIPTION_MARKERS.iter().any(|marker| text.contains(marker)))
        .cloned();
    let kind = if services.iter().any(|marker| marker == "MSS pipeline filter") {
        MilesProviderKind::Flt
    } else if services.iter().any(|marker| marker == "ASI codec") {
        MilesProviderKind::Asi
    } else if services.iter().any(|marker| {
        marker == "MSS 3D audio services" || marker == "M3D_set_provider_preference"
    }) {
        MilesProviderKind::M3d
    } else {
        return Err(AudioError::BadPe {
            reason: "no MSS service marker",
        });
    };

    Ok(MilesFile {
        kind,
        exports,
        services,
        description,
    })
}

fn u16_at(data: &[u8], at: usize) -> Option<u16> {
    data.get(at..at + 2)
        .map(|bytes| u16::from_le_bytes(bytes.try_into().unwrap()))
}

fn u32_at(data: &[u8], at: usize) -> Option<u32> {
    data.get(at..at + 4)
        .map(|bytes| u32::from_le_bytes(bytes.try_into().unwrap()))
}

fn rva_to_offset(data: &[u8], section_table: usize, sections: usize, rva: u32) -> Option<usize> {
    for index in 0..sections {
        let section = section_table + index * 40;
        let virtual_size = u32_at(data, section + 8)?;
        let virtual_address = u32_at(data, section + 12)?;
        let raw_size = u32_at(data, section + 16)?;
        let raw_pointer = u32_at(data, section + 20)?;
        let span = virtual_size.max(raw_size);
        if rva >= virtual_address && rva < virtual_address.saturating_add(span) {
            let offset = (raw_pointer + (rva - virtual_address)) as usize;
            if offset < data.len() {
                return Some(offset);
            }
        }
    }
    None
}

fn read_c_string(data: &[u8], at: usize) -> String {
    const LIMIT: usize = 512;
    let end = data[at..]
        .iter()
        .take(LIMIT)
        .position(|&byte| byte == 0)
        .map(|length| at + length)
        .unwrap_or((at + LIMIT).min(data.len()));
    String::from_utf8_lossy(&data[at..end]).into_owned()
}

/// Printable ASCII runs of at least four bytes.
fn ascii_strings(data: &[u8]) -> Vec<String> {
    let mut out = Vec::new();
    let mut start = None;
    for (index, &byte) in data.iter().enumerate() {
        if (0x20..=0x7E).contains(&byte) {
            if start.is_none() {
                start = Some(index);
            }
        } else if let Some(begin) = start.take() {
            if index - begin >= 4 {
                out.push(String::from_utf8_lossy(&data[begin..index]).into_owned());
            }
        }
    }
    if let Some(begin) = start {
        if data.len() - begin >= 4 {
            out.push(String::from_utf8_lossy(&data[begin..]).into_owned());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Minimal PE32 with one section and one export name. `extra` strings are
    /// placed behind the export name inside the section.
    fn build_pe(exports: &[&str], extra: &[&str]) -> Vec<u8> {
        let mut data = vec![0u8; 0x400];
        data[0..2].copy_from_slice(b"MZ");
        data[0x3C..0x40].copy_from_slice(&0x80u32.to_le_bytes());
        data[0x80..0x84].copy_from_slice(b"PE\0\0");
        data[0x86..0x88].copy_from_slice(&1u16.to_le_bytes()); // NumberOfSections
        data[0x94..0x96].copy_from_slice(&0xE0u16.to_le_bytes()); // SizeOfOptionalHeader

        let optional = 0x98usize;
        data[optional..optional + 2].copy_from_slice(&0x10Bu16.to_le_bytes());
        data[optional + 92..optional + 94].copy_from_slice(&16u16.to_le_bytes());
        data[optional + 96..optional + 100].copy_from_slice(&0x1000u32.to_le_bytes()); // export RVA
        data[optional + 100..optional + 104].copy_from_slice(&40u32.to_le_bytes());

        let section = optional + 0xE0;
        data[section + 8..section + 12].copy_from_slice(&0x200u32.to_le_bytes()); // VirtualSize
        data[section + 12..section + 16].copy_from_slice(&0x1000u32.to_le_bytes()); // VirtualAddress
        data[section + 16..section + 20].copy_from_slice(&0x200u32.to_le_bytes()); // SizeOfRawData
        data[section + 20..section + 24].copy_from_slice(&0x200u32.to_le_bytes()); // PointerToRawData

        // Export directory at RVA 0x1000 -> file 0x200.
        let directory = 0x200usize;
        data[directory + 20..directory + 24]
            .copy_from_slice(&(exports.len() as u32).to_le_bytes());
        data[directory + 24..directory + 28]
            .copy_from_slice(&(exports.len() as u32).to_le_bytes());
        data[directory + 28..directory + 32].copy_from_slice(&0x1030u32.to_le_bytes());
        data[directory + 32..directory + 36].copy_from_slice(&0x1028u32.to_le_bytes());
        data[directory + 36..directory + 40].copy_from_slice(&0x1034u32.to_le_bytes());

        let mut string_offset = 0x240usize;
        for (index, name) in exports.iter().enumerate() {
            let rva = 0x1000 + (string_offset - 0x200) as u32;
            data[0x228 + index * 4..0x22C + index * 4].copy_from_slice(&rva.to_le_bytes());
            data[0x230 + index * 4..0x234 + index * 4].copy_from_slice(&rva.to_le_bytes());
            data[0x234 + index * 2..0x236 + index * 2]
                .copy_from_slice(&(index as u16).to_le_bytes());
            data[string_offset..string_offset + name.len()].copy_from_slice(name.as_bytes());
            string_offset += name.len() + 1;
        }
        for text in extra {
            data[string_offset..string_offset + text.len()].copy_from_slice(text.as_bytes());
            string_offset += text.len() + 1;
        }
        data
    }

    #[test]
    fn identifies_rib_provider() {
        let data = build_pe(
            &["_RIB_Main@8"],
            &["MSS 3D audio services", "Miles Fast 2D Positional Audio"],
        );
        let file = parse_miles_pe(&data).unwrap();
        assert_eq!(file.exports, vec!["_RIB_Main@8".to_string()]);
        assert_eq!(file.kind, MilesProviderKind::M3d);
        assert!(file.services.iter().any(|s| s == "MSS 3D audio services"));
        assert_eq!(
            file.description.as_deref(),
            Some("Miles Fast 2D Positional Audio")
        );
    }

    #[test]
    fn non_pe_buffer_is_rejected() {
        assert!(matches!(
            parse_miles_pe(&[0u8; 128]),
            Err(AudioError::BadPe { .. })
        ));
    }

    #[test]
    fn kind_comes_from_the_extension() {
        assert_eq!(
            MilesProviderKind::from_path(Path::new("msssoft.m3d")),
            Some(MilesProviderKind::M3d)
        );
        assert_eq!(
            MilesProviderKind::from_path(Path::new("mssmp3.ASI")),
            Some(MilesProviderKind::Asi)
        );
        assert_eq!(
            MilesProviderKind::from_path(Path::new("mssdsp.flt")),
            Some(MilesProviderKind::Flt)
        );
        assert_eq!(MilesProviderKind::from_path(Path::new("mss32.dll")), None);
    }
}
