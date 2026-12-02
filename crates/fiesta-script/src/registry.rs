//! Script loading through the authored client root.
//!
//! No script bytes are copied into the repository. `AssetRoot` resolves the
//! installed files case-insensitively, exactly like every other game asset.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use fiesta_links::root::AssetRoot;

use crate::ScriptError;
use crate::chunk::{Chunk, parse_chunk};

const SCRIPTS: [(&str, &str); 7] = [
    ("common", "LuaScript/common.script"),
    ("Tutorial", "LuaScript/Tutorial/Tutorial.script"),
    ("TutorialData", "LuaScript/Tutorial/TutorialData.script"),
    ("TutorialFunc", "LuaScript/Tutorial/TutorialFunc.script"),
    ("NewbieImprove", "LuaScript/NewbieImprove/NewbieImprove.script"),
    ("NewbieData", "LuaScript/NewbieImprove/NewbieData.script"),
    ("NewbieFunc", "LuaScript/NewbieImprove/NewbieFunc.script"),
];

#[derive(Clone, Debug, Default)]
pub struct ScriptRegistry {
    chunks: HashMap<String, Chunk>,
}

impl ScriptRegistry {
    /// Empty registry for structural tests that run a single chunk.
    pub fn empty() -> Self {
        Self::default()
    }

    pub fn is_empty(&self) -> bool {
        self.chunks.is_empty()
    }

    pub fn from_client(client: impl Into<PathBuf>) -> Result<Self, ScriptError> {
        Self::with_root(&AssetRoot::with_client(client))
    }

    /// Load all seven shipped scripts from an existing client root.
    pub fn with_root(root: &AssetRoot) -> Result<Self, ScriptError> {
        let mut chunks = HashMap::new();
        for (module, relative) in SCRIPTS {
            let path = root
                .resolve(Path::new(relative))
                .ok_or_else(|| ScriptError::MissingModule(module.to_owned()))?;
            let bytes = fs::read(&path).map_err(|e| {
                ScriptError::IoError(format!("{}: {e}", path.display()))
            })?;
            chunks.insert(module.to_owned(), parse_chunk(&bytes)?);
        }
        Ok(Self { chunks })
    }

    pub fn get(&self, module: &str) -> Option<&Chunk> {
        self.chunks.get(module)
    }

    pub fn names(&self) -> Vec<String> {
        let mut names: Vec<String> = self.chunks.keys().cloned().collect();
        names.sort();
        names
    }
}
