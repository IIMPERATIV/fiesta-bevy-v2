//! Logical menu asset IDs and the one registry that resolves them.
//!
//! The account screen must not build `resmenu/...` paths itself. This module
//! owns the menu IDs, their relative paths and the active menu roots. The
//! active profile is the menu-domain projection of the ContentProfile
//! contract; today it is the single default profile built from `ClientRoots`.

use std::fmt;
use std::path::{Path, PathBuf};

use bevy::prelude::*;
use fiesta_links::AssetRoot;

/// Stable logical ID for one authored menu asset.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MenuAssetId {
    AccountBackground,
    AccountLoginPanel,
    AccountServerList,
    AccountExit,
    AccountSpawnApps,
    AccountOption,
    AccountOptionSet,
    MessageWindow,
    AccountVignette,
    AccountPublisher,
    AccountAragon,
    CharSelectBackground,
    CharSelectCamera43,
    CharSelectCamera169,
    CharSelectPanel,
    CharSelectGlow,
    CharSelectFairy,
    StartupBackground,
    StartupProgress,
    FontSet,
    FontIni,
    FontRod,
    FontWhitrabt,
}

impl MenuAssetId {
    pub const ALL: [Self; 23] = [
        Self::AccountBackground,
        Self::AccountLoginPanel,
        Self::AccountServerList,
        Self::AccountExit,
        Self::AccountSpawnApps,
        Self::AccountOption,
        Self::AccountOptionSet,
        Self::MessageWindow,
        Self::AccountVignette,
        Self::AccountPublisher,
        Self::AccountAragon,
        Self::CharSelectBackground,
        Self::CharSelectCamera43,
        Self::CharSelectCamera169,
        Self::CharSelectPanel,
        Self::CharSelectGlow,
        Self::CharSelectFairy,
        Self::StartupBackground,
        Self::StartupProgress,
        Self::FontSet,
        Self::FontIni,
        Self::FontRod,
        Self::FontWhitrabt,
    ];

    /// Assets every menu profile must supply. `Option.nif` and `OptionSet.nif`
    /// are COMPACT-only, `MessageWin.nif` is optional for profiles that do not
    /// ship a system prompt, and the client font files are optional because
    /// the OS fonts and the default font are marked fallbacks.
    pub const fn is_required(self) -> bool {
        !matches!(
            self,
            Self::AccountOption
                | Self::AccountOptionSet
                | Self::MessageWindow
                | Self::CharSelectBackground
                | Self::CharSelectCamera43
                | Self::CharSelectCamera169
                | Self::CharSelectPanel
                | Self::CharSelectGlow
                | Self::CharSelectFairy
                | Self::FontRod
                | Self::FontWhitrabt
        )
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::AccountBackground => "menu.account.background",
            Self::AccountLoginPanel => "menu.account.login_panel",
            Self::AccountServerList => "menu.account.server_list",
            Self::AccountExit => "menu.account.exit",
            Self::AccountSpawnApps => "menu.account.spawn_apps",
            Self::AccountOption => "menu.account.option",
            Self::AccountOptionSet => "menu.account.option_set",
            Self::MessageWindow => "menu.common.message_window",
            Self::AccountVignette => "menu.account.vignette",
            Self::AccountPublisher => "menu.account.publisher",
            Self::AccountAragon => "menu.account.aragon",
            Self::CharSelectBackground => "menu.charselect.background",
            Self::CharSelectCamera43 => "menu.charselect.camera_4_3",
            Self::CharSelectCamera169 => "menu.charselect.camera_16_9",
            Self::CharSelectPanel => "menu.charselect.panel",
            Self::CharSelectGlow => "menu.charselect.glow",
            Self::CharSelectFairy => "menu.charselect.fairy",
            Self::StartupBackground => "menu.loading.startup.background",
            Self::StartupProgress => "menu.loading.startup.progress",
            Self::FontSet => "menu.font.set",
            Self::FontIni => "menu.font.ini",
            Self::FontRod => "menu.font.rod",
            Self::FontWhitrabt => "menu.font.whitrabt",
        }
    }

    /// Relative authored path. This is the only menu module allowed to spell
    /// a `resmenu/...` or `ressystem/...` path.
    pub const fn relative_path(self) -> &'static str {
        match self {
            Self::AccountBackground => "resmenu/account/LoginBackground.nif",
            Self::AccountLoginPanel => "resmenu/account/LoginInputPanel.nif",
            Self::AccountServerList => "resmenu/account/LoginServerList.nif",
            Self::AccountExit => "resmenu/account/Exit.nif",
            Self::AccountSpawnApps => "resmenu/account/SpawnAppsButton.nif",
            Self::AccountOption => "resmenu/account/Option.nif",
            Self::AccountOptionSet => "resmenu/account/OptionSet.nif",
            Self::MessageWindow => "resmenu/Common/MessageWin.nif",
            Self::AccountVignette => "resmenu/account/darkround.tga",
            Self::AccountPublisher => "resmenu/account/Publisher.tga",
            Self::AccountAragon => "resmenu/account/aragon.tga",
            Self::CharSelectBackground => "resmenu/charselect/selectBack.nif",
            Self::CharSelectCamera43 => "resmenu/charselect/SelectCam_4_3.nif",
            Self::CharSelectCamera169 => "resmenu/charselect/SelectCam_16_9.nif",
            Self::CharSelectPanel => "resmenu/charselect/SelectPanel.nif",
            Self::CharSelectGlow => "resmenu/charselect/CharacterGlowall.nif",
            Self::CharSelectFairy => "resmenu/charselect/fairy.nif",
            Self::StartupBackground => "resmenu/loading/NowLoading.TGA",
            Self::StartupProgress => "resmenu/loading/ProgressBar.tga",
            Self::FontSet => "ressystem/FontSet.shn",
            Self::FontIni => "ressystem/font.ini",
            Self::FontRod => "ressystem/rod.ttf",
            Self::FontWhitrabt => "ressystem/whitrabt.ttf",
        }
    }
}

/// Menu-domain projection of the active ContentProfile.
///
/// `roots` is the coherent profile root list. `menu_roots` is the optional
/// menu-domain override; an empty override means `roots`. The full profile
/// store and per-domain mixing belong to GAME-003, not this slice.
#[derive(Resource, Clone, Debug, Default)]
pub struct MenuProfile {
    pub id: String,
    pub label: String,
    pub locale: Option<String>,
    pub roots: Vec<PathBuf>,
    pub menu_roots: Vec<PathBuf>,
}

impl MenuProfile {
    /// Today's single default profile: the menu uses the ordered client roots.
    pub fn default_from_roots(roots: Vec<PathBuf>) -> Self {
        Self {
            id: "default".to_string(),
            label: "Default".to_string(),
            locale: None,
            roots,
            menu_roots: Vec::new(),
        }
    }

    /// Projects the active content profile onto the menu domain. The profile
    /// store is owned by `fiesta_links::settings`; this type only carries the
    /// values the menu consumes.
    pub fn from_settings(profile: &fiesta_links::settings::Profile) -> Self {
        Self {
            id: profile.id.clone(),
            label: profile.label.clone(),
            locale: profile.locale.clone(),
            roots: profile.roots.clone(),
            menu_roots: profile.domain_roots("menu").to_vec(),
        }
    }

    pub fn menu_roots(&self) -> &[PathBuf] {
        if self.menu_roots.is_empty() {
            &self.roots
        } else {
            &self.menu_roots
        }
    }
}

/// Relative paths the menu requires from a valid client root. GAME-003 uses
/// this list to validate a selected installation before the scene starts.
pub fn required_relative_paths() -> Vec<&'static Path> {
    MenuAssetId::ALL
        .iter()
        .filter(|id| id.is_required())
        .map(|id| Path::new(id.relative_path()))
        .collect()
}

/// One resolved menu asset and the root that supplied it.
#[derive(Clone, Debug)]
pub struct ResolvedMenuAsset {
    pub id: MenuAssetId,
    pub path: PathBuf,
    pub root: PathBuf,
    pub root_index: usize,
}

/// One resolved relative path without a static `MenuAssetId`. Used for the
/// family-named client font files (`ressystem/<family>.ttf`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedRelativeAsset {
    pub path: PathBuf,
    pub root: PathBuf,
    pub root_index: usize,
}

/// Typed failure when no active root supplies a menu asset.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuAssetError {
    pub id: MenuAssetId,
    pub profile_id: String,
    pub relative: PathBuf,
    pub tried: Vec<PathBuf>,
}

impl fmt::Display for MenuAssetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "menu asset {} (profile {}) not found as {}; tried",
            self.id.as_str(),
            self.profile_id,
            self.relative.display()
        )?;
        for path in &self.tried {
            write!(f, " {}", path.display())?;
        }
        Ok(())
    }
}

impl std::error::Error for MenuAssetError {}

/// The only menu path resolver. `resolve` is pure apart from the optional
/// asset trace, so tests build it from temporary roots without a Bevy app.
#[derive(Resource, Clone, Debug, Default)]
pub struct MenuAssetMap {
    profile_id: String,
    roots: Vec<AssetRoot>,
}

impl MenuAssetMap {
    pub fn from_profile(profile: &MenuProfile) -> Self {
        Self {
            profile_id: profile.id.clone(),
            roots: profile
                .menu_roots()
                .iter()
                .cloned()
                .map(AssetRoot::with_client)
                .collect(),
        }
    }

    pub fn resolve(&self, id: MenuAssetId) -> Result<ResolvedMenuAsset, MenuAssetError> {
        let relative = Path::new(id.relative_path());
        let mut tried = Vec::with_capacity(self.roots.len());
        for (root_index, root) in self.roots.iter().enumerate() {
            tried.push(root.client.join(relative));
            if let Some(path) = root.resolve(relative) {
                let resolved = ResolvedMenuAsset {
                    id,
                    path,
                    root: root.client.clone(),
                    root_index,
                };
                if std::env::var_os("MENU_ASSET_TRACE").is_some() {
                    println!(
                        "menu asset: {} -> {} (profile {}, root {}: {})",
                        resolved.id.as_str(),
                        resolved.path.display(),
                        self.profile_id,
                        resolved.root_index,
                        resolved.root.display()
                    );
                }
                return Ok(resolved);
            }
        }
        let error = MenuAssetError {
            id,
            profile_id: self.profile_id.clone(),
            relative: relative.to_path_buf(),
            tried,
        };
        if std::env::var_os("MENU_ASSET_TRACE").is_some() {
            eprintln!("{error}");
        }
        Err(error)
    }

    /// Resolves a relative path that has no static `MenuAssetId`, such as a
    /// family-named font file. The trace is the same as `resolve`.
    pub fn resolve_relative(&self, relative: &Path) -> Option<ResolvedRelativeAsset> {
        for (root_index, root) in self.roots.iter().enumerate() {
            if let Some(path) = root.resolve(relative) {
                let resolved = ResolvedRelativeAsset {
                    path,
                    root: root.client.clone(),
                    root_index,
                };
                if std::env::var_os("MENU_ASSET_TRACE").is_some() {
                    println!(
                        "menu asset: relative {} -> {} (profile {}, root {}: {})",
                        relative.display(),
                        resolved.path.display(),
                        self.profile_id,
                        resolved.root_index,
                        resolved.root.display()
                    );
                }
                return Some(resolved);
            }
        }
        None
    }

    /// Resolves the client font file named after an authored family. The
    /// authored `verdana.ttf` string in the client binary is the measured
    /// shape; both `ressystem/<family>.ttf` and the root-level file are tried.
    pub fn resolve_font_family(&self, family: &str) -> Option<ResolvedRelativeAsset> {
        if family.is_empty() {
            return None;
        }
        for extension in ["ttf", "otf"] {
            for relative in [
                format!("ressystem/{family}.{extension}"),
                format!("{family}.{extension}"),
            ] {
                if let Some(asset) = self.resolve_relative(Path::new(&relative)) {
                    return Some(asset);
                }
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static NEXT: AtomicUsize = AtomicUsize::new(0);

    fn temp_root() -> PathBuf {
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("fiesta_menu_assets_{}_{id}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        path
    }

    fn write_asset(root: &Path, id: MenuAssetId) {
        let path = root.join(id.relative_path());
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, b"x").unwrap();
    }

    #[test]
    fn every_registered_id_resolves_from_the_first_root() {
        let root = temp_root();
        for id in MenuAssetId::ALL {
            write_asset(&root, id);
        }
        let map = MenuAssetMap::from_profile(&MenuProfile::default_from_roots(vec![root.clone()]));
        for id in MenuAssetId::ALL {
            let resolved = map.resolve(id).expect("registered asset resolves");
            assert_eq!(resolved.id, id);
            assert_eq!(resolved.root_index, 0);
            assert_eq!(resolved.root, root);
            assert!(resolved.path.is_file());
        }
    }

    #[test]
    fn root_order_wins_and_matching_is_case_insensitive() {
        let first = temp_root();
        let second = temp_root();
        let id = MenuAssetId::AccountBackground;
        let path = first.join("resmenu/account/loginbackground.nif");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, b"x").unwrap();
        write_asset(&second, id);

        let map = MenuAssetMap::from_profile(&MenuProfile::default_from_roots(vec![
            first.clone(),
            second,
        ]));
        let resolved = map.resolve(id).expect("asset resolves");
        assert_eq!(resolved.root_index, 0);
        assert_eq!(resolved.root, first);
        assert!(resolved.path.is_file());
    }

    #[test]
    fn menu_domain_override_wins_over_the_profile_roots() {
        let profile_root = temp_root();
        let menu_root = temp_root();
        let id = MenuAssetId::AccountLoginPanel;
        write_asset(&menu_root, id);
        let mut profile = MenuProfile::default_from_roots(vec![profile_root]);
        profile.menu_roots = vec![menu_root.clone()];

        let resolved = MenuAssetMap::from_profile(&profile)
            .resolve(id)
            .expect("menu domain asset resolves");
        assert_eq!(resolved.root, menu_root);
    }

    #[test]
    fn missing_asset_is_a_typed_error() {
        let root = temp_root();
        let map = MenuAssetMap::from_profile(&MenuProfile::default_from_roots(vec![root.clone()]));
        let error = map
            .resolve(MenuAssetId::AccountAragon)
            .expect_err("missing asset is an error");
        assert_eq!(error.id, MenuAssetId::AccountAragon);
        assert_eq!(error.profile_id, "default");
        assert_eq!(error.tried.len(), 1);
        let text = error.to_string();
        assert!(text.contains("menu.account.aragon"));
        assert!(text.contains("resmenu/account/aragon.tga"));
    }

    #[test]
    fn settings_profile_projects_the_menu_domain() {
        let mut profile = fiesta_links::settings::Profile {
            id: "compact-de".to_string(),
            label: "COMPACT (DE)".to_string(),
            locale: Some("de".to_string()),
            roots: vec![PathBuf::from("root")],
            ..Default::default()
        };
        profile
            .domains
            .insert("menu".to_string(), vec![PathBuf::from("menu-root")]);
        let menu = MenuProfile::from_settings(&profile);
        assert_eq!(menu.id, "compact-de");
        assert_eq!(menu.label, "COMPACT (DE)");
        assert_eq!(menu.locale.as_deref(), Some("de"));
        assert_eq!(menu.menu_roots(), [PathBuf::from("menu-root")]);
    }

    #[test]
    fn required_paths_cover_every_required_id() {
        let required = MenuAssetId::ALL
            .iter()
            .filter(|id| id.is_required())
            .count();
        assert_eq!(required_relative_paths().len(), required);
        assert!(!MenuAssetId::AccountOption.is_required());
        assert!(!MenuAssetId::AccountOptionSet.is_required());
        assert!(!MenuAssetId::MessageWindow.is_required());
        assert!(!MenuAssetId::FontRod.is_required());
        assert!(!MenuAssetId::FontWhitrabt.is_required());
        assert!(MenuAssetId::AccountBackground.is_required());
        assert!(MenuAssetId::FontSet.is_required());
        assert!(MenuAssetId::FontIni.is_required());
    }

    #[test]
    fn family_fonts_follow_root_order() {
        let first = temp_root();
        let second = temp_root();
        let map = MenuAssetMap::from_profile(&MenuProfile::default_from_roots(vec![
            first.clone(),
            second.clone(),
        ]));
        let path = second.join("ressystem/verdana.ttf");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, b"x").unwrap();
        let resolved = map.resolve_font_family("verdana").expect("second root");
        assert_eq!(resolved.root_index, 1);
        assert_eq!(resolved.root, second);

        let path = first.join("ressystem/verdana.ttf");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, b"x").unwrap();
        let resolved = map.resolve_font_family("verdana").expect("first root");
        assert_eq!(resolved.root_index, 0);
        assert_eq!(resolved.root, first);
    }

    #[test]
    fn no_menu_module_builds_a_resmenu_or_ressystem_path() {
        for (name, source) in [
            ("mod.rs", include_str!("mod.rs")),
            ("decor.rs", include_str!("decor.rs")),
            ("panels.rs", include_str!("panels.rs")),
            ("scene.rs", include_str!("scene.rs")),
            ("account.rs", include_str!("account.rs")),
            ("options.rs", include_str!("options.rs")),
            ("message.rs", include_str!("message.rs")),
            ("font.rs", include_str!("font.rs")),
            ("particles.rs", include_str!("particles.rs")),
            ("particle_fixture.rs", include_str!("particle_fixture.rs")),
            ("startup.rs", include_str!("startup.rs")),
        ] {
            assert!(
                !source.contains("\"resmenu"),
                "{name} builds a resmenu path outside assets.rs"
            );
            assert!(
                !source.contains("\"ressystem"),
                "{name} builds a font path outside assets.rs"
            );
        }
    }
}
