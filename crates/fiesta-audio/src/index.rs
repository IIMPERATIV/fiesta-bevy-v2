//! Name based resolution for authored sound references (M8.1 D5).
//!
//! `AmbienceSound` and `DamageSoundInfo` reference files by name only. The
//! corpus mixes case (`SFX_Clock.WAV`, `sfx_pig01.wav`), writes `.mp3` for
//! files that exist as `.wav`, and repeats names in `ressound\` and
//! `ressound\Interface`. The rule is fixed in M8.1 2.4 / D5.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use crate::error::AudioError;

#[derive(Debug, Default)]
pub struct SoundIndex {
    /// Lowercase file name -> candidates, paths relative to `ressound`.
    by_name: HashMap<String, Vec<PathBuf>>,
}

impl SoundIndex {
    pub fn build(ressound: &Path) -> Result<Self, AudioError> {
        let mut files = Vec::new();
        crate::collect_files(ressound, &mut files)?;
        let mut by_name: HashMap<String, Vec<PathBuf>> = HashMap::new();
        for path in files {
            let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
                continue;
            };
            let relative = path.strip_prefix(ressound).unwrap_or(&path).to_path_buf();
            by_name
                .entry(name.to_ascii_lowercase())
                .or_default()
                .push(relative);
        }
        for candidates in by_name.values_mut() {
            // Shallowest path first: `ressound\X.wav` before
            // `ressound\Interface\X.wav`.
            // TWEAK (M8.1): root-over-interface, keine Belegstelle im Client
            candidates.sort_by_key(|path| {
                (
                    path.components().count(),
                    path.to_string_lossy().to_ascii_lowercase(),
                )
            });
        }
        Ok(Self { by_name })
    }

    /// D5 order: exact (case-insensitive) -> stem + `.wav` -> stem + `.mp3`.
    /// Returns the shallowest candidate and never repairs an unknown name.
    pub fn resolve(&self, reference: &str) -> Option<PathBuf> {
        let reference = reference.trim();
        if reference.is_empty() {
            return None;
        }
        if let Some(first) = self
            .by_name
            .get(&reference.to_ascii_lowercase())
            .and_then(|candidates| candidates.first())
        {
            return Some(first.clone());
        }
        let stem = Path::new(reference)
            .file_stem()
            .and_then(|stem| stem.to_str())?
            .to_ascii_lowercase();
        if let Some(first) = self
            .by_name
            .get(&format!("{stem}.wav"))
            .and_then(|candidates| candidates.first())
        {
            return Some(first.clone());
        }
        if let Some(first) = self
            .by_name
            .get(&format!("{stem}.mp3"))
            .and_then(|candidates| candidates.first())
        {
            return Some(first.clone());
        }
        None
    }

    /// All exact-name candidates, shallowest first. Lets the report show the
    /// ambiguous root/`Interface` pairs without hiding them.
    pub fn candidates(&self, reference: &str) -> Vec<PathBuf> {
        self.by_name
            .get(&reference.trim().to_ascii_lowercase())
            .cloned()
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!(
                "fiesta-audio-index-{}-{name}",
                std::process::id()
            ));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(dir.join("Interface")).unwrap();
            Self(dir)
        }

        fn path(&self) -> &Path {
            &self.0
        }

        fn touch(&self, relative: &str) {
            let path = self.0.join(relative);
            std::fs::write(path, b"fixture").unwrap();
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn resolves_exact_case_insensitively() {
        let dir = TempDir::new("exact");
        dir.touch("SFX_Clock.WAV");
        let index = SoundIndex::build(dir.path()).unwrap();
        assert_eq!(
            index.resolve("SFX_clock.wav"),
            Some(PathBuf::from("SFX_Clock.WAV"))
        );
    }

    #[test]
    fn falls_back_from_mp3_to_wav() {
        let dir = TempDir::new("stem");
        dir.touch("sfx_pig01.wav");
        let index = SoundIndex::build(dir.path()).unwrap();
        assert_eq!(
            index.resolve("sfx_pig01.mp3"),
            Some(PathBuf::from("sfx_pig01.wav"))
        );
        assert!(index.candidates("sfx_pig01.mp3").is_empty());
    }

    #[test]
    fn resolves_without_extension() {
        let dir = TempDir::new("noext");
        dir.touch("sfx_air01.wav");
        let index = SoundIndex::build(dir.path()).unwrap();
        assert_eq!(
            index.resolve("sfx_air01"),
            Some(PathBuf::from("sfx_air01.wav"))
        );
    }

    #[test]
    fn root_wins_and_candidates_stay_visible() {
        let dir = TempDir::new("root");
        dir.touch("sfx_itemclick.wav");
        dir.touch("Interface/sfx_itemclick.wav");
        let index = SoundIndex::build(dir.path()).unwrap();
        assert_eq!(
            index.resolve("sfx_itemclick.wav"),
            Some(PathBuf::from("sfx_itemclick.wav"))
        );
        assert_eq!(
            index.candidates("sfx_itemclick.wav"),
            vec![
                PathBuf::from("sfx_itemclick.wav"),
                PathBuf::from("Interface").join("sfx_itemclick.wav"),
            ]
        );
    }

    #[test]
    fn unknown_reference_stays_unknown() {
        let dir = TempDir::new("unknown");
        dir.touch("Bera.mp3");
        let index = SoundIndex::build(dir.path()).unwrap();
        assert_eq!(index.resolve("sandbug.mp3"), None);
        assert_eq!(index.resolve("SFX_EldPriDn01W.mp3"), None);
    }
}
