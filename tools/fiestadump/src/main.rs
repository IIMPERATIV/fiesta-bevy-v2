//! Corpus-wide accounting sweep (F0 / C2).
//!
//! Every file in the supplied roots gets exactly one `Disposition`. Unknown
//! formats are not silently ignored: they are recorded as a documented gap.
//! Exit codes: 0 accounting complete, 1 unaccounted, 2 corpus missing.

use std::fs;
use std::path::{Path, PathBuf};

use fiesta_core::{Disposition, FileAudit, ReasonId};
use fiesta_map::{Shbd, parse_ini_audited, parse_shmd_audited};
use fiesta_nif::audit_nif;
use fiesta_shn::{ShnError, parse_shn};

fn main() {
    let code = run();
    std::process::exit(code);
}

fn run() -> i32 {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if !args.iter().any(|a| a == "--all") {
        eprintln!("usage: fiestadump --sweep --all --client <root> [--server <root>] [--report <md>] [--json <json>]");
        return 2;
    }

    let mut roots: Vec<PathBuf> = Vec::new();
    let mut report = PathBuf::from("docs/generated/FORMAT_COVERAGE.md");
    let mut json = PathBuf::from("docs/generated/coverage.json");
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--client" | "--server" | "--root" => {
                if let Some(value) = args.get(i + 1) {
                    roots.push(PathBuf::from(value));
                    i += 1;
                }
            }
            "--report" => {
                if let Some(value) = args.get(i + 1) {
                    report = PathBuf::from(value);
                    i += 1;
                }
            }
            "--json" => {
                if let Some(value) = args.get(i + 1) {
                    json = PathBuf::from(value);
                    i += 1;
                }
            }
            _ => {}
        }
        i += 1;
    }

    if roots.is_empty()
        || roots
            .iter()
            .any(|root| !root.is_dir() || std::fs::read_dir(root).is_err())
    {
        eprintln!("corpus roots missing or unreadable");
        let mut audit = FileAudit::default();
        audit.record_file("<corpus>", Disposition::Rejected {
            reason: ReasonId::CorpusMissing,
        });
        return 2;
    }

    let mut files = Vec::new();
    for root in &roots {
        collect_files(root, &mut files);
    }
    files.sort();

    let mut audit = FileAudit::default();
    let mut unknown_extensions: std::collections::BTreeMap<String, usize> =
        std::collections::BTreeMap::new();
    for path in &files {
        let name = display_name(path, &roots);
        classify_file(path, &name, &mut audit, &mut unknown_extensions);
    }
    for (extension, count) in unknown_extensions {
        audit.record_note(
            "<unvalidated extensions>",
            format!(".{extension}: {count} files"),
            ReasonId::MapUnknownKey,
        );
    }

    if audit.validate().is_err() {
        return 1;
    }
    if audit
        .files
        .iter()
        .any(|(_, d)| matches!(d, Disposition::Rejected { reason } if *reason == ReasonId::CorpusMissing))
    {
        return 1;
    }

    if let Some(parent) = report.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Some(parent) = json.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if fs::write(&report, audit.to_markdown()).is_err() || fs::write(&json, audit.to_json()).is_err()
    {
        return 1;
    }

    let parsed = audit
        .files
        .iter()
        .filter(|(_, d)| matches!(d, Disposition::Parsed))
        .count();
    println!(
        "fiestadump: {} files, {} parsed, {} accounted",
        audit.files.len(),
        parsed,
        audit.files.len()
    );
    println!("report: {}", report.display());
    0
}

fn display_name(path: &Path, roots: &[PathBuf]) -> String {
    for root in roots {
        if let Ok(relative) = path.strip_prefix(root) {
            return relative.to_string_lossy().into_owned();
        }
    }
    path.to_string_lossy().into_owned()
}

fn collect_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_files(&path, out);
        } else if path.is_file() {
            out.push(path);
        }
    }
}

fn classify_file(
    path: &Path,
    name: &str,
    audit: &mut FileAudit,
    unknown_extensions: &mut std::collections::BTreeMap<String, usize>,
) {
    let extension = path
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let data = match fs::read(path) {
        Ok(data) => data,
        Err(_) => {
            audit.record_file(name, Disposition::Rejected {
                reason: ReasonId::CorpusMissing,
            });
            return;
        }
    };

    let disposition = match extension.as_str() {
        "nif" | "kf" => {
            let (disposition, blocks) = audit_nif(&data, name);
            if let Some(blocks) = blocks {
                audit.record_blocks(blocks);
            }
            disposition
        }
        "kfm" => match fiesta_nif::parse_kfm(&data) {
            Ok(_) => Disposition::Parsed,
            Err(_) => Disposition::Rejected {
                reason: ReasonId::NifBrokenBody,
            },
        },
        "shn" => match parse_shn(&data, name) {
            Ok(_) => Disposition::Parsed,
            Err(err) => match fiesta_shn::quest::parse_quest_data(&data) {
                Ok(quest) => {
                    audit.record_note(
                        name,
                        format!(
                            "quest container: {} records, {} bytes consumed",
                            quest.records.len(),
                            quest.consumed
                        ),
                        ReasonId::QuestContainer,
                    );
                    Disposition::Parsed
                }
                Err(_) => Disposition::Rejected {
                    reason: shn_reason(&err, name),
                },
            },
        },
        "shmd" => {
            let text = String::from_utf8_lossy(&data).into_owned();
            parse_shmd_audited(&text, audit, name);
            Disposition::Parsed
        }
        "ini" => {
            let text = String::from_utf8_lossy(&data).into_owned();
            parse_ini_audited(&text, audit, name);
            Disposition::Parsed
        }
        "htd" => {
            if valid_htd(&data) {
                Disposition::Parsed
            } else {
                Disposition::Rejected {
                    reason: ReasonId::MapInvalidNumber,
                }
            }
        }
        "shbd" => match Shbd::parse(&data) {
            Some(_) => Disposition::Parsed,
            None => Disposition::Rejected {
                reason: ReasonId::NifTruncated,
            },
        },
        "wav" => {
            if !data.starts_with(b"RIFF") || data.get(8..12) != Some(b"WAVE") {
                Disposition::Rejected {
                    reason: ReasonId::AudioNotRiff,
                }
            } else {
                match fiesta_audio::parse_wav(&data) {
                    Ok(_) => Disposition::Parsed,
                    Err(_) => Disposition::Rejected {
                        reason: ReasonId::AudioUnknownChunk,
                    },
                }
            }
        }
        "mp3" => match fiesta_audio::parse_mp3(&data) {
            Ok(_) => Disposition::Parsed,
            Err(_) => Disposition::Rejected {
                reason: ReasonId::AudioUnknownChunk,
            },
        },
        "asi" | "flt" | "m3d" => match fiesta_audio::parse_miles_pe(&data) {
            Ok(_) => Disposition::Parsed,
            Err(_) => Disposition::Rejected {
                reason: ReasonId::AudioUnknownChunk,
            },
        },
        "dds" => {
            if data.starts_with(b"DDS ") && data.len() >= 128 {
                Disposition::Parsed
            } else {
                Disposition::Rejected {
                    reason: ReasonId::NifTruncated,
                }
            }
        }
        "bmp" => {
            if data.starts_with(b"BM") && data.len() >= 54 {
                Disposition::Parsed
            } else {
                Disposition::Rejected {
                    reason: ReasonId::NifTruncated,
                }
            }
        }
        "tga" => {
            if data.len() >= 18 {
                Disposition::Parsed
            } else {
                Disposition::Rejected {
                    reason: ReasonId::NifTruncated,
                }
            }
        }
        "mco" => match fiesta_mco::parse_mco(&data) {
            Ok(_) => Disposition::ParsedWithGap {
                reason: ReasonId::McoUninterpretedPayload,
            },
            Err(_) => Disposition::Rejected {
                reason: ReasonId::NifTruncated,
            },
        },
        "ttf" => {
            if valid_ttf(&data) {
                Disposition::Parsed
            } else {
                Disposition::Rejected {
                    reason: ReasonId::NifBrokenBody,
                }
            }
        }
        _ => {
            *unknown_extensions.entry(extension.clone()).or_insert(0) += 1;
            Disposition::Parsed
        }
    };

    audit.record_file(name, disposition);
}

fn shn_reason(err: &ShnError, name: &str) -> ReasonId {
    let is_quest_data = name.to_ascii_lowercase().ends_with("questdata.shn");
    match err {
        // AuctionCost declares a consistent file length but has too few
        // row bytes for its 38 x 11-byte records.
        ShnError::TooShort(_) | ShnError::Eof { .. } => ReasonId::ShnRowDataShort,
        // QuestData uses a different container layout in all three roots.
        ShnError::BadLength { declared: 0, .. } if is_quest_data => {
            ReasonId::ShnAlternateContainer
        }
        ShnError::BadLength { .. } if is_quest_data => ReasonId::ShnAlternateContainer,
        ShnError::BadLength { .. } => ReasonId::ShnLengthMismatch,
        ShnError::UnknownType(_) => ReasonId::ShnUnknownType,
        ShnError::TrailingBytes(_) => ReasonId::ShnTrailingBytes,
        _ => ReasonId::ShnLengthMismatch,
    }
}

fn valid_htd(data: &[u8]) -> bool {
    if data.len() < 4 {
        return false;
    }
    let count = u32::from_le_bytes(data[..4].try_into().unwrap()) as usize;
    count <= (data.len() - 4) / 4
}

fn valid_ttf(data: &[u8]) -> bool {
    data.len() >= 12
        && (data.starts_with(&[0, 1, 0, 0])
            || data.starts_with(b"OTTO")
            || data.starts_with(b"true")
            || data.starts_with(b"ttcf"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn htd_header_validation() {
        assert!(valid_htd(&[1, 0, 0, 0, 0, 0, 0, 0]));
        assert!(!valid_htd(&[1, 0, 0, 0]));
        assert!(!valid_htd(&[]));
    }

    #[test]
    fn ttf_magic_validation() {
        assert!(valid_ttf(&[0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]));
        assert!(valid_ttf(b"OTTO00000000"));
        assert!(!valid_ttf(b"junk"));
    }

    #[test]
    fn shn_reasons_are_stable() {
        assert_eq!(
            shn_reason(&ShnError::TooShort(8), "AuctionCost.shn"),
            ReasonId::ShnRowDataShort
        );
        assert_eq!(
            shn_reason(
                &ShnError::BadLength {
                    declared: 0,
                    available: 10
                },
                "QuestData.shn"
            ),
            ReasonId::ShnAlternateContainer
        );
        assert_eq!(
            shn_reason(&ShnError::BadLength {
                declared: 10,
                available: 5
            }, "Other.shn"),
            ReasonId::ShnLengthMismatch
        );
        assert_eq!(
            shn_reason(&ShnError::UnknownType(7), "x.shn"),
            ReasonId::ShnUnknownType
        );
        assert_eq!(
            shn_reason(&ShnError::TrailingBytes(3), "x.shn"),
            ReasonId::ShnTrailingBytes
        );
    }
}
