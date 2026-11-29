//! Character data links (F2.2).
//!
//! Every path and selector here comes from `ChrBasicEquip`, `ChrCreateEquip`,
//! `FaceInfo`, `HairInfo` or `HairColorInfo`. The logic was moved verbatim out
//! of `game/src/main.rs`; no per-asset tweak was added on the way.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use fiesta_shn::{ShnRegistry, ShnRow};

use crate::AssetRoot;

/// Basic class names in `ChrClass` order, proven by `ChrCreateEquip`.
pub const CLASS_NAMES: [&str; 6] = [
    "Fighter", "Archer", "Cleric", "Mage", "Joker", "Sentinel",
];

/// Basic class index used by `ChrBasicEquip`. The order comes from the
/// starting weapon in `ChrCreateEquip`, not from a preference.
pub fn class_index(name: &str) -> Option<usize> {
    match name.to_ascii_lowercase().as_str() {
        "fighter" => Some(0),
        "archer" => Some(1),
        "cleric" => Some(2),
        "mage" => Some(3),
        "joker" => Some(4),
        "sentinel" => Some(5),
        _ => None,
    }
}

/// `FaceInfo` column prefix per class, proven by file names such as
/// `fighter-m-face000.dds` in `FT_F_Male`.
pub fn face_column_prefix(class: usize) -> &'static str {
    match class {
        0 => "F",
        1 => "A",
        2 => "C",
        3 => "M",
        4 => "J",
        _ => "S",
    }
}

pub fn class_sex_from_dir(path: &Path) -> Option<(usize, bool)> {
    let name = path.file_name()?.to_str()?;
    let (class, sex) = name.rsplit_once('-')?;
    let male = match sex {
        "m" => true,
        "f" => false,
        _ => return None,
    };
    Some((class_index(class)?, male))
}

pub fn shn_row_number(row: &ShnRow, index: usize) -> Option<f64> {
    row.values.get(index).and_then(|value| value.as_f64())
}

pub fn shn_row_text(row: &ShnRow, index: usize) -> &str {
    row.values
        .get(index)
        .and_then(|value| value.as_str())
        .unwrap_or("")
}

#[derive(Clone, Debug)]
pub struct CharacterLinks<'a> {
    registry: &'a ShnRegistry,
    client: PathBuf,
}

impl<'a> CharacterLinks<'a> {
    pub fn new(registry: &'a ShnRegistry, client: &Path) -> Self {
        Self {
            registry,
            client: client.to_path_buf(),
        }
    }

    /// For lookups that only need tables and a supplied class directory.
    pub fn from_registry(registry: &'a ShnRegistry) -> Self {
        Self::new(registry, Path::new(""))
    }

    pub fn with_root(registry: &'a ShnRegistry, root: &AssetRoot) -> Self {
        Self::new(registry, &root.client)
    }

    /// Class folder (`Fighter-m`, `Mage-f`, ...) to its set NIF.
    /// `ChrBasicEquip` maps the class to `MSetNo`/`FSetNo`.
    pub fn body(&self, selector: &str) -> Option<PathBuf> {
        let (class, sex) = selector.rsplit_once('-')?;
        let male = match sex {
            "m" => true,
            "f" => false,
            _ => return None,
        };
        let class_index = class_index(class)? as f64;
        let table = self.registry.table("ChrBasicEquip")?;
        let class_i = table.column("ChrClass")?;
        let set_i = table.column(if male { "MSetNo" } else { "FSetNo" })?;
        let row = table
            .rows
            .iter()
            .find(|row| shn_row_number(row, class_i) == Some(class_index))?;
        let set = shn_row_number(row, set_i)? as u32;
        let body = self
            .client
            .join("reschar")
            .join(selector)
            .join(format!("set{set:03}.nif"));
        body.is_file().then_some(body)
    }

    /// Resolve an actor through `MobViewInfo`: `InxName` or `FileName` to the
    /// real NIF and KFM under `reschar/<FileName>`. `FileName` is the model
    /// key; 2388 of 2878 rows differ from `InxName`.
    pub fn actor_paths(&self, selector: &str) -> Option<(PathBuf, Option<PathBuf>)> {
        let table = self.registry.table("MobViewInfo")?;
        let inx_i = table.column("InxName")?;
        let file_i = table.column("FileName")?;
        let row = table.rows.iter().find(|row| {
            shn_row_text(row, inx_i).eq_ignore_ascii_case(selector)
                || shn_row_text(row, file_i).eq_ignore_ascii_case(selector)
        })?;
        let file_name = shn_row_text(row, file_i);
        let folder = self.client.join("reschar").join(file_name);
        if !folder.is_dir() {
            return None;
        }
        let eponym = folder.join(format!("{file_name}.nif"));
        let nif = if eponym.is_file() {
            eponym
        } else {
            let mut nifs: Vec<PathBuf> = std::fs::read_dir(&folder)
                .ok()?
                .flatten()
                .map(|entry| entry.path())
                .filter(|path| {
                    path.extension()
                        .and_then(|ext| ext.to_str())
                        .map(|ext| ext.eq_ignore_ascii_case("nif"))
                        .unwrap_or(false)
                })
                .collect();
            nifs.sort();
            nifs.into_iter().next()?
        };
        let stem = nif.file_stem()?.to_str()?.to_string();
        let mut kfm_candidates = vec![
            folder.join(format!("{file_name}.kfm")),
            folder.join(format!("{stem}.kfm")),
        ];
        let kfm = if let Some(found) = kfm_candidates
            .drain(..)
            .find(|path| path.is_file())
        {
            Some(found)
        } else {
            let mut kfms: Vec<PathBuf> = std::fs::read_dir(&folder)
                .ok()?
                .flatten()
                .map(|entry| entry.path())
                .filter(|path| {
                    path.extension()
                        .and_then(|ext| ext.to_str())
                        .map(|ext| ext.eq_ignore_ascii_case("kfm"))
                        .unwrap_or(false)
                })
                .collect();
            kfms.sort();
            kfms.into_iter().next()
        };
        Some((nif, kfm))
    }

    pub fn face_texture(&self, class_dir: &Path, row: usize) -> Option<PathBuf> {
        let name = class_dir.file_name()?.to_str()?;
        let (class, male) = class_sex_from_dir(class_dir)?;
        let table = self.registry.table("FaceInfo")?;
        let ft_i = table.column(&format!(
            "FT_{}_{}",
            face_column_prefix(class),
            if male { "Male" } else { "Female" }
        ))?;
        let ft = shn_row_number(table.rows.get(row)?, ft_i)? as u32;
        let path = class_dir.join(format!("{}-face{ft:03}.dds", name.to_ascii_lowercase()));
        path.is_file().then_some(path)
    }

    pub fn face_mesh(&self, class_dir: &Path, row: usize) -> Option<PathBuf> {
        let (class, male) = class_sex_from_dir(class_dir)?;
        let table = self.registry.table("FaceInfo")?;
        let fm_i = table.column(&format!(
            "FM_{}_{}",
            face_column_prefix(class),
            if male { "Male" } else { "Female" }
        ))?;
        let fm = shn_row_number(table.rows.get(row)?, fm_i)? as u32;
        if fm == 0 {
            return None;
        }
        let path = class_dir.join(format!("Face{fm:03}.nif"));
        path.is_file().then_some(path)
    }

    pub fn face_row_count(&self) -> usize {
        self.registry
            .table("FaceInfo")
            .map(|table| table.rows.len())
            .unwrap_or(0)
    }

    pub fn face_row_label(&self, row: usize) -> String {
        let Some(table) = self.registry.table("FaceInfo") else {
            return row.to_string();
        };
        let Some(name_i) = table.column("FaceName") else {
            return row.to_string();
        };
        table
            .rows
            .get(row)
            .map(|entry| shn_row_text(entry, name_i).to_string())
            .unwrap_or_else(|| row.to_string())
    }

    pub fn hair_rows_for(&self, class_dir: &Path) -> Vec<usize> {
        let Some((class, male)) = class_sex_from_dir(class_dir) else {
            return Vec::new();
        };
        let column = match class {
            0 => "fighter",
            1 => "archer",
            2 => "cleric",
            3 => "mage",
            4 => "Joker",
            _ => "Sentinel",
        };
        let Some(table) = self.registry.table("HairInfo") else {
            return Vec::new();
        };
        let Some(column) = table.column(column) else {
            return Vec::new();
        };
        let want = if male { 1.0 } else { 2.0 };
        table
            .rows
            .iter()
            .enumerate()
            .filter(|(_, row)| shn_row_number(row, column) == Some(want))
            .map(|(index, _)| index)
            .collect()
    }

    pub fn hair_selector(&self, row: usize) -> Option<String> {
        let table = self.registry.table("HairInfo")?;
        let index_i = table.column("IndexName")?;
        Some(shn_row_text(table.rows.get(row)?, index_i).to_string())
    }

    pub fn hair_row_label(&self, row: usize) -> String {
        let Some(table) = self.registry.table("HairInfo") else {
            return row.to_string();
        };
        let Some(index_i) = table.column("IndexName") else {
            return row.to_string();
        };
        let Some(name_i) = table.column("HairName") else {
            return row.to_string();
        };
        let Some(entry) = table.rows.get(row) else {
            return row.to_string();
        };
        format!(
            "{} ({})",
            shn_row_text(entry, index_i),
            shn_row_text(entry, name_i)
        )
    }

    pub fn hair_color_count(&self) -> usize {
        self.registry
            .table("HairColorInfo")
            .map(|table| table.rows.len())
            .unwrap_or(0)
    }

    pub fn hair_color_texture(&self, row: usize) -> Option<String> {
        let table = self.registry.table("HairColorInfo")?;
        let name_i = table.column("ColorTextureName")?;
        let name = shn_row_text(table.rows.get(row)?, name_i);
        if name.is_empty() || name == "-" {
            return None;
        }
        Some(format!("{name}.tga"))
    }

    pub fn hair_color_label(&self, row: usize) -> String {
        let Some(table) = self.registry.table("HairColorInfo") else {
            return row.to_string();
        };
        let Some(name_i) = table.column("Name") else {
            return row.to_string();
        };
        table
            .rows
            .get(row)
            .map(|entry| shn_row_text(entry, name_i).to_string())
            .unwrap_or_else(|| row.to_string())
    }

    /// `HairInfo` selector to concrete NIF paths and the row's texture name.
    pub fn hair_paths(&self, class_dir: &Path, selector: &str) -> Vec<(PathBuf, String)> {
        let Some(table) = self.registry.table("HairInfo") else {
            return Vec::new();
        };
        let dir_name = class_dir
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("");
        let (class_name, gender) = match dir_name.rsplit_once('-') {
            Some((class, "m")) => (class, 1.0),
            Some((class, "f")) => (class, 2.0),
            _ => return Vec::new(),
        };
        let class_column = match class_name {
            "Fighter" => "fighter",
            "Archer" => "archer",
            "Cleric" => "cleric",
            "Mage" => "mage",
            "Joker" => "Joker",
            "Sentinel" => "Sentinel",
            _ => return Vec::new(),
        };
        let (Some(class_i), Some(id_i), Some(index_i), Some(name_i)) = (
            table.column(class_column),
            table.column("ID"),
            table.column("IndexName"),
            table.column("HairName"),
        ) else {
            return Vec::new();
        };
        let selector_id = selector.parse::<f64>().ok();
        let Some(row) = table.rows.iter().find(|row| {
            if shn_row_number(row, class_i) != Some(gender) {
                return false;
            }
            shn_row_text(row, index_i).eq_ignore_ascii_case(selector)
                || shn_row_text(row, name_i).eq_ignore_ascii_case(selector)
                || selector_id.is_some_and(|id| shn_row_number(row, id_i) == Some(id))
        }) else {
            return Vec::new();
        };

        let common = class_dir.parent().map(|parent| {
            parent
                .join("Common")
                .join(if gender == 1.0 { "M" } else { "F" })
        });
        let mut out = Vec::new();
        for (column, texture_column) in [
            ("acModelName_Front", "FrontTex"),
            ("acModelName_Bottom", "BottomTex"),
            ("acModelName_Top", "TopTex"),
            ("acModelName_Acc", "Acc1Tex"),
            ("acModelName_Acc2", "Acc2Tex"),
            ("acModelName_Acc3", "Acc3Tex"),
        ] {
            let Some(index) = table.column(column) else {
                continue;
            };
            let raw = shn_row_text(row, index);
            if raw.is_empty() || raw == "-" {
                continue;
            }
            let texture = table
                .column(texture_column)
                .map(|texture_index| shn_row_text(row, texture_index).to_string())
                .unwrap_or_default();
            let stripped = raw.strip_prefix("_S_").unwrap_or(raw);
            let mut candidates = Vec::new();
            for model in [raw, stripped] {
                candidates.push(class_dir.join(format!("{model}.nif")));
                if let Some(common) = &common {
                    candidates.push(common.join(format!("{model}.nif")));
                }
            }
            if let Some(path) = candidates.into_iter().find(|path| path.is_file()) {
                out.push((path, texture));
            }
        }
        out
    }

    pub fn hair_styles(&self, row: usize) -> HashSet<String> {
        let mut out = HashSet::new();
        let Some(table) = self.registry.table("HairInfo") else {
            return out;
        };
        let Some(entry) = table.rows.get(row) else {
            return out;
        };
        for column in [
            "acModelName_Front",
            "acModelName_Bottom",
            "acModelName_Top",
            "acModelName_Acc",
            "acModelName_Acc2",
            "acModelName_Acc3",
        ] {
            let Some(index) = table.column(column) else {
                continue;
            };
            let raw = shn_row_text(entry, index);
            if raw.is_empty() || raw == "-" {
                continue;
            }
            for name in [
                raw,
                raw.strip_prefix("_S_").unwrap_or(raw),
                raw.strip_prefix("_C_").unwrap_or(raw),
            ] {
                out.insert(name.to_string());
            }
        }
        out
    }
}
