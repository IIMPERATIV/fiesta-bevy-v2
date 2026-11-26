//! Small dependency-free map manifest.
//!
//! The manifest is an INI-style file so it can be parsed without adding
//! `serde`/`toml` to the runtime. One section per map, keys are deliberately
//! few and stable. Unknown keys are reported, never ignored silently.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub const DEFAULT_MANIFEST: &str = "maps/manifest.ini";

#[derive(Clone, Debug, Default)]
pub struct MapEntry {
    pub name: String,
    pub shmd: String,
    pub client: Option<PathBuf>,
    pub distance: Option<f32>,
    pub minimap: Option<String>,
    pub prefer_client: Vec<String>,
    pub terrain_rotate_180: bool,
    pub sky_scale: Option<f32>,
}

#[derive(Clone, Debug, Default)]
pub struct MapManifest {
    entries: HashMap<String, MapEntry>,
}

impl MapManifest {
    pub fn parse(text: &str) -> (Self, Vec<String>) {
        let mut manifest = MapManifest::default();
        let mut warnings = Vec::new();
        let mut current: Option<MapEntry> = None;

        for (line_number, raw) in text.lines().enumerate() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
                continue;
            }
            if let Some(name) = line.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
                if let Some(entry) = current.take() {
                    manifest.insert(entry, &mut warnings);
                }
                let name = name.trim();
                if name.is_empty() {
                    warnings.push(format!("manifest line {}: empty section name", line_number + 1));
                    current = None;
                } else {
                    current = Some(MapEntry {
                        name: name.to_string(),
                        ..MapEntry::default()
                    });
                }
                continue;
            }

            let Some((key, value)) = line.split_once('=') else {
                warnings.push(format!(
                    "manifest line {}: expected key = value, got {line:?}",
                    line_number + 1
                ));
                continue;
            };
            let key = key.trim().to_ascii_lowercase();
            let value = value.trim().trim_matches('"').to_string();
            let Some(entry) = current.as_mut() else {
                warnings.push(format!(
                    "manifest line {}: key {key:?} outside a section",
                    line_number + 1
                ));
                continue;
            };

            match key.as_str() {
                "shmd" | "map" => entry.shmd = value,
                "client" => {
                    if value.is_empty() {
                        warnings.push(format!(
                            "manifest line {}: empty client path",
                            line_number + 1
                        ));
                    } else {
                        entry.client = Some(PathBuf::from(expand_env(&value)));
                    }
                }
                "distance" => match value.parse::<f32>() {
                    Ok(distance) if distance.is_finite() && distance > 0.0 => {
                        entry.distance = Some(distance);
                    }
                    _ => warnings.push(format!(
                        "manifest line {}: invalid distance {value:?}",
                        line_number + 1
                    )),
                },
                "minimap" => entry.minimap = Some(value),
                "terrain_rotate_180" => match value.to_ascii_lowercase().as_str() {
                    "1" | "true" | "yes" | "on" => entry.terrain_rotate_180 = true,
                    "0" | "false" | "no" | "off" => entry.terrain_rotate_180 = false,
                    _ => warnings.push(format!(
                        "manifest line {}: invalid boolean {value:?}",
                        line_number + 1
                    )),
                },
                "sky_scale" => match value.parse::<f32>() {
                    Ok(scale) if scale.is_finite() && scale > 0.0 => {
                        entry.sky_scale = Some(scale);
                    }
                    _ => warnings.push(format!(
                        "manifest line {}: invalid sky_scale {value:?}",
                        line_number + 1
                    )),
                },
                "prefer_client" => {
                    for path in value.split(',') {
                        let path = normalize_asset_path(path);
                        if !path.is_empty() {
                            entry.prefer_client.push(path);
                        }
                    }
                }
                _ => warnings.push(format!(
                    "manifest line {}: unknown key {key:?} in [{}]",
                    line_number + 1,
                    entry.name
                )),
            }
        }

        if let Some(entry) = current {
            manifest.insert(entry, &mut warnings);
        }
        (manifest, warnings)
    }

    fn insert(&mut self, entry: MapEntry, warnings: &mut Vec<String>) {
        if entry.shmd.is_empty() {
            warnings.push(format!("manifest [{}]: missing shmd", entry.name));
            return;
        }
        let key = entry.name.to_ascii_lowercase();
        if let Some(previous) = self.entries.get(&key) {
            warnings.push(format!(
                "manifest [{}]: duplicate section, replacing {}",
                entry.name, previous.shmd
            ));
        }
        self.entries.insert(key, entry);
    }

    pub fn get(&self, name: &str) -> Option<&MapEntry> {
        self.entries.get(&name.to_ascii_lowercase())
    }

    pub fn entries(&self) -> impl Iterator<Item = &MapEntry> {
        self.entries.values()
    }

}

pub fn find_manifest() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("MAP_MANIFEST") {
        let path = PathBuf::from(path);
        if path.is_file() {
            return Some(path);
        }
        eprintln!("MAP_MANIFEST does not exist: {}", path.display());
    }

    let mut directory = std::env::current_dir().ok()?;
    for _ in 0..6 {
        let candidate = directory.join(DEFAULT_MANIFEST);
        if candidate.is_file() {
            return Some(candidate);
        }
        if !directory.pop() {
            break;
        }
    }
    None
}

pub fn load(path: &Path) -> Result<MapManifest, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|error| format!("read manifest {}: {error}", path.display()))?;
    let (manifest, warnings) = MapManifest::parse(&text);
    for warning in warnings {
        eprintln!("manifest: {warning}");
    }
    Ok(manifest)
}

pub fn resolve_client_path(path: &Path) -> PathBuf {
    if path.is_absolute() {
        return path.to_path_buf();
    }
    std::env::current_dir()
        .map(|cwd| cwd.join(path))
        .unwrap_or_else(|_| path.to_path_buf())
}

pub fn resolve_shmd(client: &Path, shmd: &str) -> Option<PathBuf> {
    let shmd = PathBuf::from(expand_env(shmd));
    if shmd.is_absolute() {
        return shmd.is_file().then_some(shmd);
    }
    let local = client.join(&shmd);
    if local.is_file() {
        return Some(local);
    }
    let cwd = std::env::current_dir().ok()?.join(&shmd);
    cwd.is_file().then_some(cwd)
}

pub fn normalize_asset_path(path: &str) -> String {
    path.trim()
        .replace('\\', "/")
        .trim_start_matches("./")
        .to_ascii_lowercase()
}

fn expand_env(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let bytes = value.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        let start = if bytes[index] == b'%' {
            Some((index + 1, b'%'))
        } else if bytes[index] == b'$' {
            Some((index + 1, b'$'))
        } else {
            None
        };
        let Some((name_start, terminator)) = start else {
            out.push(bytes[index] as char);
            index += 1;
            continue;
        };

        let mut end = name_start;
        while end < bytes.len() {
            let byte = bytes[end];
            let valid = byte.is_ascii_alphanumeric() || byte == b'_';
            let is_terminator = if terminator == b'%' {
                byte == b'%'
            } else {
                !valid
            };
            if is_terminator {
                break;
            }
            end += 1;
        }

        let name = &value[name_start..end];
        let closing = if terminator == b'%' {
            (end < bytes.len() && bytes[end] == b'%').then_some(end + 1)
        } else {
            Some(end)
        };
        if let Some(next) = closing {
            if let Ok(replacement) = std::env::var(name) {
                out.push_str(&replacement);
                index = next;
                continue;
            }
        }

        out.push(bytes[index] as char);
        index += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_sections_and_overrides() {
        let text = r#"
            # comment
            [Eld]
            shmd = resmap/field/Eld/Eld.shmd
            distance = 3000
            terrain_rotate_180 = true
            prefer_client = resmap/field/eld/sanctuary.nif
            minimap = resmenu/minimap/Eld.dds

            [rou]
            map = resmap/field/Rou/Rou.shmd
        "#;
        let (manifest, warnings) = MapManifest::parse(text);
        assert!(warnings.is_empty(), "{warnings:?}");
        let eld = manifest.get("eld").expect("eld entry");
        assert_eq!(eld.shmd, "resmap/field/Eld/Eld.shmd");
        assert_eq!(eld.distance, Some(3000.0));
        assert!(eld.terrain_rotate_180);
        assert_eq!(
            eld.prefer_client,
            vec!["resmap/field/eld/sanctuary.nif"]
        );
        assert_eq!(eld.minimap.as_deref(), Some("resmenu/minimap/Eld.dds"));
        assert!(manifest.get("ROU").is_some());
    }

    #[test]
    fn reports_unknown_keys_and_missing_shmd() {
        let text = r#"
            [broken]
            distance = 100
            mystery = 1
        "#;
        let (manifest, warnings) = MapManifest::parse(text);
        assert!(manifest.entries.is_empty());
        assert!(warnings.iter().any(|line| line.contains("missing shmd")));
        assert!(warnings.iter().any(|line| line.contains("unknown key")));
    }

    #[test]
    fn normalizes_asset_paths() {
        assert_eq!(
            normalize_asset_path(".\\resmap\\field\\Eld\\sanctuary.nif"),
            "resmap/field/eld/sanctuary.nif"
        );
    }

    #[test]
    fn expands_environment_variables() {
        let key = "FIESTA_MANIFEST_TEST_VAR";
        unsafe { std::env::set_var(key, "C:/fixture") };
        assert_eq!(expand_env("%FIESTA_MANIFEST_TEST_VAR%/map.shmd"), "C:/fixture/map.shmd");
        assert_eq!(expand_env("$FIESTA_MANIFEST_TEST_VAR/map.shmd"), "C:/fixture/map.shmd");
        unsafe { std::env::remove_var(key) };
    }
}
