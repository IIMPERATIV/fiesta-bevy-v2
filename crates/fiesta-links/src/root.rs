//! Canonical client-root resolution (F2.1).
//!
//! The authored asset tree is case-insensitive in practice and sometimes
//! omits a texture extension. Those rules live here, not in `main.rs`. Root
//! precedence is a `ValueSource::Fallback`, never a silent switch: an asset
//! found through a canonical root carries `AssetRootPrecedence`.

use std::path::{Component, Path, PathBuf};

use fiesta_core::{FallbackReason, ValueSource};

use crate::LinkError;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AssetRoot {
    /// Canonical client root from `maps/manifest.ini` or `--client`.
    pub client: PathBuf,
    /// Optional server root (`9Data/Shine`) for server tables.
    pub server: Option<PathBuf>,
}

impl AssetRoot {
    /// Resolve the canonical client root the same way the game does: first
    /// sorted manifest entry with a client path, checked as a directory.
    pub fn from_manifest(path: &Path) -> Result<Self, LinkError> {
        if !path.is_file() {
            return Err(LinkError::MissingManifest);
        }
        let manifest =
            fiesta_map::manifest::load(path).map_err(|_| LinkError::MissingManifest)?;
        let mut entries: Vec<_> = manifest.entries().collect();
        entries.sort_by_key(|entry| entry.name.to_ascii_lowercase());
        let client = entries
            .into_iter()
            .find_map(|entry| entry.client.clone())
            .map(|path| fiesta_map::manifest::resolve_client_path(&path))
            .ok_or(LinkError::MissingManifest)?;
        if !client.is_dir() {
            return Err(LinkError::MissingManifest);
        }
        Ok(Self {
            client,
            server: None,
        })
    }

    pub fn with_client(client: impl Into<PathBuf>) -> Self {
        Self {
            client: client.into(),
            server: None,
        }
    }

    pub fn with_roots(client: impl Into<PathBuf>, server: impl Into<PathBuf>) -> Self {
        Self {
            client: client.into(),
            server: Some(server.into()),
        }
    }

    /// Resolve a relative asset path to a file. Exact spelling first, then
    /// case-insensitive component by component.
    pub fn resolve(&self, relative: &Path) -> Option<PathBuf> {
        resolve_in(&self.client, relative, false)
            .or_else(|| {
                self.server
                    .as_ref()
                    .and_then(|root| resolve_in(root, relative, false))
            })
    }

    /// Same as [`resolve`], named explicitly for callers that want the
    /// case-insensitive rule to be visible in their code.
    pub fn resolve_case_insensitive(&self, relative: &Path) -> Option<PathBuf> {
        self.resolve(relative)
    }

    /// Resolve a directory, for example `reschar/<FileName>`.
    pub fn resolve_dir(&self, relative: &Path) -> Option<PathBuf> {
        resolve_in(&self.client, relative, true)
    }

    /// Try a path without a known extension with each supplied extension.
    /// The first existing file wins in the given order.
    pub fn resolve_with_extensions(&self, base: &Path, extensions: &[&str]) -> Option<PathBuf> {
        if let Some(found) = self.resolve(base) {
            return Some(found);
        }
        let text = base.to_string_lossy();
        for extension in extensions {
            let candidate = PathBuf::from(format!("{text}.{extension}"));
            if let Some(found) = self.resolve(&candidate) {
                return Some(found);
            }
        }
        None
    }

    /// Prefer the canonical client root over a foreign map-local root.
    ///
    /// The comparison is done on the longest trailing component sequence
    /// that resolves under `self.client`. If it does, the canonical path is
    /// returned as a `Fallback` with `AssetRootPrecedence`; it is not an
    /// authored link. If nothing resolves, the original path is returned
    /// with the same reason so the caller can report it.
    pub fn prefer_canonical(&self, path: &Path) -> ValueSource<PathBuf> {
        let components: Vec<_> = path.components().collect();
        for start in 0..components.len() {
            let mut relative = PathBuf::new();
            for component in &components[start..] {
                relative.push(component.as_os_str());
            }
            if let Some(found) = resolve_in(&self.client, &relative, false) {
                return ValueSource::Fallback {
                    value: found,
                    reason: FallbackReason::AssetRootPrecedence,
                };
            }
        }
        ValueSource::Fallback {
            value: path.to_path_buf(),
            reason: FallbackReason::AssetRootPrecedence,
        }
    }
}

fn resolve_in(root: &Path, relative: &Path, want_dir: bool) -> Option<PathBuf> {
    if relative.as_os_str().is_empty() {
        return root.is_dir().then(|| root.to_path_buf());
    }
    let mut current = root.to_path_buf();
    for component in relative.components() {
        match component {
            Component::Prefix(prefix) => current.push(prefix.as_os_str()),
            Component::RootDir => return None, // absolute paths are not relative assets
            Component::CurDir => {}
            Component::ParentDir => {
                current.pop();
            }
            Component::Normal(name) => {
                let exact = current.join(name);
                if exact.exists() {
                    current = exact;
                    continue;
                }
                let found = std::fs::read_dir(&current)
                    .ok()?
                    .flatten()
                    .find(|entry| entry.file_name().eq_ignore_ascii_case(name))?;
                current = found.path();
            }
        }
    }
    if want_dir {
        current.is_dir().then_some(current)
    } else {
        current.is_file().then_some(current)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static NEXT: AtomicUsize = AtomicUsize::new(0);

    fn temp_root() -> PathBuf {
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("fiesta_links_{}_{id}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        path
    }

    fn write(root: &Path, relative: &str) -> PathBuf {
        // Split on '/' so the expected PathBuf uses native separators.
        let path = root.join(relative.split('/').collect::<PathBuf>());
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, b"x").unwrap();
        path
    }

    #[test]
    fn resolves_case_insensitively() {
        let root = temp_root();
        let expected = write(&root, "ResChar/Fighter-m/Set200.nif");
        let root = AssetRoot::with_client(&root);
        let resolved = root
            .resolve(Path::new("reschar/fighter-m/set200.nif"))
            .expect("file resolves");
        assert!(resolved.is_file());
        assert!(resolved
            .to_string_lossy()
            .eq_ignore_ascii_case(&expected.to_string_lossy()));
        let folder = root
            .resolve_dir(Path::new("RESCHAR/Fighter-M"))
            .expect("folder resolves");
        assert!(folder.is_dir());
        assert!(folder
            .to_string_lossy()
            .eq_ignore_ascii_case(&expected.parent().unwrap().to_string_lossy()));
    }

    #[test]
    fn extensions_are_tried_in_order() {
        let root = temp_root();
        let expected = write(&root, "Common/Hair000.dds");
        let root = AssetRoot::with_client(&root);
        let resolved = root
            .resolve_with_extensions(Path::new("common/hair000"), &["tga", "dds"])
            .expect("extension fallback resolves");
        assert!(resolved.is_file());
        assert!(resolved
            .to_string_lossy()
            .eq_ignore_ascii_case(&expected.to_string_lossy()));
    }

    #[test]
    fn canonical_root_is_a_marked_fallback() {
        let root = temp_root();
        let expected = write(&root, "resmap/field/eld/sanctuary.nif");
        let root = AssetRoot::with_client(&root);
        let foreign = PathBuf::from("/other/client/resmap/field/eld/sanctuary.nif");
        let source = root.prefer_canonical(&foreign);
        assert_eq!(source.value_ref(), &expected);
        match &source {
            ValueSource::Fallback { reason, .. } => {
                assert_eq!(*reason, FallbackReason::AssetRootPrecedence);
            }
            _ => panic!("root precedence is never an authored link"),
        }
    }

    #[test]
    fn absolute_relative_path_is_not_resolved() {
        let root = temp_root();
        let root = AssetRoot::with_client(&root);
        assert_eq!(root.resolve(Path::new("/etc/passwd")), None);
    }
}
