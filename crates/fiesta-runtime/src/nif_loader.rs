//! Authoritative NIF root resolution and loading (F3.9).
//!
//! The game asks for an authored path from a SHMD or a KFM. Root precedence
//! and the `prefer_client` override live here, not in the scene systems.

use std::collections::HashSet;
use std::fmt;
use std::path::{Path, PathBuf};

use fiesta_nif::{Kfm, KfmError, Nif, NifError};

/// Why a file could not be turned into a typed model. The call site decides
/// whether that is fatal or a skip; the loader only reports it.
#[derive(Debug)]
pub enum LoadError {
    Read { path: PathBuf, source: std::io::Error },
    Nif { path: PathBuf, source: NifError },
    Kfm { path: PathBuf, source: KfmError },
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Read { path, source } => write!(f, "read {}: {source}", path.display()),
            Self::Nif { path, source } => write!(f, "parse {}: {source}", path.display()),
            Self::Kfm { path, source } => write!(f, "parse {}: {source}", path.display()),
        }
    }
}

impl std::error::Error for LoadError {}

/// Reads and parses one NIF at an already resolved path.
pub fn read_nif(path: &Path) -> Result<Nif, LoadError> {
    let data = std::fs::read(path).map_err(|source| LoadError::Read {
        path: path.to_path_buf(),
        source,
    })?;
    fiesta_nif::parse(&data).map_err(|source| LoadError::Nif {
        path: path.to_path_buf(),
        source,
    })
}

/// Reads and parses one KFM at an already resolved path.
pub fn read_kfm(path: &Path) -> Result<Kfm, LoadError> {
    let data = std::fs::read(path).map_err(|source| LoadError::Read {
        path: path.to_path_buf(),
        source,
    })?;
    fiesta_nif::parse_kfm(&data).map_err(|source| LoadError::Kfm {
        path: path.to_path_buf(),
        source,
    })
}

/// `read_nif` for optional placements: the failure is reported and `None`
/// lets the scene skip the file.
pub fn try_read_nif(path: &Path) -> Option<Nif> {
    match read_nif(path) {
        Ok(nif) => Some(nif),
        Err(error) => {
            eprintln!("{error}");
            None
        }
    }
}

pub fn try_read_kfm(path: &Path) -> Option<Kfm> {
    match read_kfm(path) {
        Ok(kfm) => Some(kfm),
        Err(error) => {
            eprintln!("{error}");
            None
        }
    }
}


/// Resolve an authored path against the ordered client roots.
///
/// `prefer_client` contains manifest-declared paths that must come from the
/// last explicit root instead of the map-local one (for example
/// `sanctuary.nif`). That decision is still a marked fallback in F2, not an
/// authored field, but it has exactly one implementation now.
pub fn resolve_client_path_roots(
    roots: &[PathBuf],
    path: &str,
    prefer_client: &HashSet<String>,
) -> Option<PathBuf> {
    let path = path
        .replace('\\', "/")
        .trim_start_matches("./")
        .to_string();
    if prefer_client.contains(&fiesta_map::manifest::normalize_asset_path(&path)) {
        for root in roots.iter().rev() {
            let candidate = root.join(&path);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
        return None;
    }
    roots
        .iter()
        .map(|root| root.join(&path))
        .find(|candidate| candidate.is_file())
}

/// Reads one NIF through the same root rules. Faithful parsing errors are
/// reported to stderr; a missing file returns `None` so the scene can skip
/// the placement.
#[derive(Clone, Debug, Default)]
pub struct NifLoader {
    roots: Vec<PathBuf>,
}

impl NifLoader {
    pub fn new(roots: Vec<PathBuf>) -> Self {
        Self { roots }
    }

    pub fn root(&self, path: &str, prefer_client: &HashSet<String>) -> Option<PathBuf> {
        resolve_client_path_roots(&self.roots, path, prefer_client)
    }

    pub fn load(
        &self,
        path: &str,
        prefer_client: &HashSet<String>,
    ) -> Option<(PathBuf, Nif)> {
        let nif_path = self.root(path, prefer_client)?;
        println!("nif: {}", nif_path.display());
        let data = match std::fs::read(&nif_path) {
            Ok(data) => data,
            Err(err) => {
                eprintln!("read {} failed: {err}", nif_path.display());
                return None;
            }
        };
        let nif = match fiesta_nif::parse(&data) {
            Ok(nif) => nif,
            Err(err) => {
                eprintln!("parse {} failed: {err}", nif_path.display());
                return None;
            }
        };
        Some((nif_path, nif))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn authored_backslashes_and_dot_prefix_are_normalised() {
        let root = std::env::temp_dir().join(format!(
            "fiesta_nif_loader_{}_{}",
            std::process::id(),
            line!()
        ));
        let file = root.join("reschar/Fighter-m/set200.nif");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, b"x").unwrap();

        let roots = vec![root.clone()];
        let found = resolve_client_path_roots(&roots, ".\\reschar\\Fighter-m\\set200.nif", &HashSet::new());
        assert_eq!(found, Some(file));
        std::fs::remove_dir_all(root).unwrap();
    }
}
