//! Local content-profile settings (GAME-003).
//!
//! The file lives outside the repository. It stores paths and profile metadata
//! only; it never contains game assets. The schema is the reference TOML from
//! `docs/architecture/content-profiles.md`.

use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::root::AssetRoot;

/// Schema version this build reads and writes.
pub const SCHEMA_VERSION: u32 = 1;

/// One coherent installation selection.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    pub id: String,
    pub label: String,
    pub version_hint: Option<String>,
    pub locale: Option<String>,
    pub roots: Vec<PathBuf>,
    pub server_root: Option<PathBuf>,
    pub domains: BTreeMap<String, Vec<PathBuf>>,
    pub fingerprint: Option<String>,
}

impl Profile {
    /// Ordered roots for one domain. An omitted or empty override uses the
    /// coherent `roots` list, as the profile contract specifies.
    pub fn domain_roots(&self, domain: &str) -> &[PathBuf] {
        self.domains
            .get(domain)
            .filter(|roots| !roots.is_empty())
            .map(Vec::as_slice)
            .unwrap_or(&self.roots)
    }
}

/// The persisted settings file.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub schema_version: u32,
    pub active_profile: Option<String>,
    pub profiles: Vec<Profile>,
}

impl Settings {
    /// An empty store at the current schema version.
    pub fn new() -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            active_profile: None,
            profiles: Vec::new(),
        }
    }

    /// Reads the settings file. A missing file is `Ok(None)`, not an error.
    pub fn load(path: &Path) -> Result<Option<Self>, SettingsError> {
        let text = match std::fs::read_to_string(path) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(error) => {
                return Err(SettingsError::Read {
                    path: path.to_path_buf(),
                    detail: error.to_string(),
                });
            }
        };
        let mut settings: Self = toml::from_str(&text).map_err(|error| SettingsError::Parse {
            path: path.to_path_buf(),
            detail: error.to_string(),
        })?;
        if settings.schema_version > SCHEMA_VERSION {
            return Err(SettingsError::UnsupportedSchema {
                path: path.to_path_buf(),
                found: settings.schema_version,
                supported: SCHEMA_VERSION,
            });
        }
        // Older files keep reading; the next save writes the current version.
        settings.schema_version = SCHEMA_VERSION;
        Ok(Some(settings))
    }

    /// Writes the file atomically through a sibling temp file.
    pub fn save(&self, path: &Path) -> Result<(), SettingsError> {
        let Some(parent) = path.parent() else {
            return Err(SettingsError::Write {
                path: path.to_path_buf(),
                detail: "path has no parent directory".to_string(),
            });
        };
        std::fs::create_dir_all(parent).map_err(|error| SettingsError::Write {
            path: path.to_path_buf(),
            detail: error.to_string(),
        })?;
        let mut value = self.clone();
        value.schema_version = SCHEMA_VERSION;
        let text = toml::to_string_pretty(&value).map_err(|error| SettingsError::Write {
            path: path.to_path_buf(),
            detail: error.to_string(),
        })?;
        let file_name = path
            .file_name()
            .ok_or_else(|| SettingsError::Write {
                path: path.to_path_buf(),
                detail: "path has no file name".to_string(),
            })?
            .to_string_lossy();
        let temporary = path.with_file_name(format!(".{file_name}.tmp"));
        std::fs::write(&temporary, text).map_err(|error| SettingsError::Write {
            path: temporary.clone(),
            detail: error.to_string(),
        })?;
        std::fs::rename(&temporary, path).map_err(|error| {
            let _ = std::fs::remove_file(&temporary);
            SettingsError::Write {
                path: path.to_path_buf(),
                detail: error.to_string(),
            }
        })
    }

    /// The active profile, or the only profile when an older file omitted the
    /// active id.
    pub fn active(&self) -> Option<&Profile> {
        match self.active_profile.as_deref().filter(|id| !id.is_empty()) {
            Some(id) => self.profiles.iter().find(|profile| profile.id == id),
            None if self.profiles.len() == 1 => self.profiles.first(),
            None => None,
        }
    }
}

/// Where the settings file comes from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SettingsSource {
    Explicit(PathBuf),
    Environment(PathBuf),
    Platform(PathBuf),
}

/// Resolves the settings path: `--settings`, then `FIESTA_SETTINGS`, then the
/// platform default.
pub fn resolve_settings_path(
    explicit: Option<PathBuf>,
    environment: Option<PathBuf>,
) -> Result<SettingsSource, SettingsError> {
    if let Some(path) = explicit {
        return Ok(SettingsSource::Explicit(path));
    }
    if let Some(path) = environment {
        return Ok(SettingsSource::Environment(path));
    }
    Ok(SettingsSource::Platform(default_settings_path()?))
}

impl SettingsSource {
    pub fn path(&self) -> &Path {
        match self {
            Self::Explicit(path) | Self::Environment(path) | Self::Platform(path) => path,
        }
    }
}

/// Platform settings location from the content-profile contract.
pub fn default_settings_path() -> Result<PathBuf, SettingsError> {
    #[cfg(target_os = "windows")]
    {
        let base = std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .ok_or(SettingsError::NoConfigDir)?;
        return Ok(base.join("fiesta-in-rust").join("settings.toml"));
    }
    #[cfg(target_os = "macos")]
    {
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .ok_or(SettingsError::NoConfigDir)?;
        return Ok(home
            .join("Library")
            .join("Application Support")
            .join("fiesta-in-rust")
            .join("settings.toml"));
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let base = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| {
                std::env::var_os("HOME")
                    .map(|home| PathBuf::from(home).join(".config"))
            })
            .ok_or(SettingsError::NoConfigDir)?;
        return Ok(base.join("fiesta-in-rust").join("settings.toml"));
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos", unix)))]
    {
        Err(SettingsError::NoConfigDir)
    }
}

/// Which input supplied the run's client root.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RootSource {
    Cli(PathBuf),
    Environment(PathBuf),
    Profile { id: String, root: PathBuf },
}

impl RootSource {
    pub fn short(&self) -> String {
        match self {
            Self::Cli(path) => format!("--client {}", path.display()),
            Self::Environment(path) => format!("FIESTA_CLIENT={}", path.display()),
            Self::Profile { id, root } => format!("profile {id} {}", root.display()),
        }
    }
}

/// Root precedence: CLI, environment, stored active profile.
pub fn resolve_root(
    cli: Option<&Path>,
    environment: Option<&Path>,
    settings: Option<&Settings>,
) -> Result<RootSource, SettingsError> {
    if let Some(path) = cli {
        return Ok(RootSource::Cli(path.to_path_buf()));
    }
    if let Some(path) = environment {
        return Ok(RootSource::Environment(path.to_path_buf()));
    }
    if let Some(settings) = settings {
        let profile = settings.active().ok_or(SettingsError::MissingProfile {
            active: settings.active_profile.clone(),
        })?;
        let root = profile
            .roots
            .first()
            .ok_or_else(|| SettingsError::EmptyRoots {
                id: profile.id.clone(),
            })?;
        return Ok(RootSource::Profile {
            id: profile.id.clone(),
            root: root.clone(),
        });
    }
    Err(SettingsError::NoRoot)
}

/// Builds the transient profile used when `--client` or `FIESTA_CLIENT` wins
/// over a stored profile. The stored profile is not rewritten.
pub fn profile_with_root(profile: Option<&Profile>, root: &Path) -> Profile {
    match profile {
        Some(profile) => {
            let mut profile = profile.clone();
            profile.roots = vec![root.to_path_buf()];
            profile.server_root = None;
            profile.domains.clear();
            profile
        }
        None => first_run_profile(root),
    }
}

/// The profile written on the first successful run.
pub fn first_run_profile(root: &Path) -> Profile {
    let locale = std::env::var("FIESTA_LOCALE")
        .ok()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| "en".to_string());
    Profile {
        id: "local".to_string(),
        label: "Local install".to_string(),
        version_hint: None,
        locale: Some(locale),
        roots: vec![root.to_path_buf()],
        server_root: None,
        domains: BTreeMap::new(),
        fingerprint: None,
    }
}

/// Required relative paths that no ordered root supplies.
pub fn missing_required(roots: &[PathBuf], required: &[&Path]) -> Vec<PathBuf> {
    required
        .iter()
        .filter(|relative| {
            !roots
                .iter()
                .any(|root| AssetRoot::with_client(root).resolve(relative).is_some())
        })
        .map(|relative| relative.to_path_buf())
        .collect()
}

/// Validates every listed root and every required file. A missing root is an
/// error even when another root could supply the files.
pub fn validate_roots(roots: &[PathBuf], required: &[&Path]) -> Result<(), SettingsError> {
    if roots.is_empty() {
        return Err(SettingsError::NoRoots);
    }
    for root in roots {
        if !root.is_dir() {
            return Err(SettingsError::NotDirectory { root: root.clone() });
        }
    }
    let missing = missing_required(roots, required);
    if missing.is_empty() {
        Ok(())
    } else {
        Err(SettingsError::MissingFiles {
            roots: roots.to_vec(),
            missing,
        })
    }
}

/// Typed settings failure. Every message names the next step.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SettingsError {
    NoConfigDir,
    NoRoot,
    NoRoots,
    MissingProfile {
        active: Option<String>,
    },
    EmptyRoots {
        id: String,
    },
    NotDirectory {
        root: PathBuf,
    },
    MissingFiles {
        roots: Vec<PathBuf>,
        missing: Vec<PathBuf>,
    },
    Read {
        path: PathBuf,
        detail: String,
    },
    Write {
        path: PathBuf,
        detail: String,
    },
    Parse {
        path: PathBuf,
        detail: String,
    },
    UnsupportedSchema {
        path: PathBuf,
        found: u32,
        supported: u32,
    },
}

impl fmt::Display for SettingsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoConfigDir => write!(
                f,
                "cannot locate the platform config directory; pass --settings <FILE>"
            ),
            Self::NoRoot => write!(
                f,
                "no Fiesta installation selected; pass --client <DIR>, set FIESTA_CLIENT, or configure an active profile"
            ),
            Self::NoRoots => write!(
                f,
                "the active profile has no roots; add at least one client root to the settings file"
            ),
            Self::MissingProfile { active } => match active {
                Some(id) => write!(
                    f,
                    "settings active_profile = {id:?} does not name a [[profiles]] entry"
                ),
                None => write!(
                    f,
                    "settings have no active_profile; set one or pass --client <DIR>"
                ),
            },
            Self::EmptyRoots { id } => write!(
                f,
                "profile {id:?} has no roots; add at least one client root"
            ),
            Self::NotDirectory { root } => {
                write!(f, "client root {} is not a directory", root.display())
            }
            Self::MissingFiles { roots, missing } => {
                write!(f, "client root")?;
                for root in roots {
                    write!(f, " {}", root.display())?;
                }
                write!(f, " is missing required files:")?;
                for path in missing {
                    write!(f, " {}", path.display())?;
                }
                Ok(())
            }
            Self::Read { path, detail } => {
                write!(f, "cannot read settings {}: {detail}", path.display())
            }
            Self::Write { path, detail } => {
                write!(f, "cannot write settings {}: {detail}", path.display())
            }
            Self::Parse { path, detail } => {
                write!(f, "cannot parse settings {}: {detail}", path.display())
            }
            Self::UnsupportedSchema {
                path,
                found,
                supported,
            } => write!(
                f,
                "settings {} use schema {found}, but this build supports {supported}",
                path.display()
            ),
        }
    }
}

impl std::error::Error for SettingsError {}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static NEXT: AtomicUsize = AtomicUsize::new(0);

    fn temp_dir(name: &str) -> PathBuf {
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "fiesta_settings_{name}_{}_{id}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        path
    }

    fn write(root: &Path, relative: &str) -> PathBuf {
        let path = root.join(relative.split('/').collect::<PathBuf>());
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, b"x").unwrap();
        path
    }

    fn sample() -> Settings {
        let mut settings = Settings::new();
        settings.active_profile = Some("compact-de".to_string());
        settings.profiles.push(Profile {
            id: "compact-de".to_string(),
            label: "COMPACT (DE)".to_string(),
            version_hint: Some("COMPACT / 2015 DE".to_string()),
            locale: Some("de".to_string()),
            roots: vec![PathBuf::from("<install>/COMPACT/Client")],
            server_root: Some(PathBuf::from("<install>/COMPACT/Server")),
            domains: BTreeMap::from([(
                "menu".to_string(),
                vec![PathBuf::from("<install>/COMPACT/Client")],
            )]),
            fingerprint: None,
        });
        settings
    }

    #[test]
    fn parses_the_reference_schema() {
        let text = r#"
schema_version = 1
active_profile = "compact-de"

[[profiles]]
id = "compact-de"
label = "COMPACT (DE)"
version_hint = "COMPACT / 2015 DE"
locale = "de"
roots = ["<install>/COMPACT/Client"]
server_root = "<install>/COMPACT/Server"

[profiles.domains]
audio = ["<install>/COMPACT/Client"]
"#;
        let settings: Settings = toml::from_str(text).unwrap();
        assert_eq!(settings.schema_version, 1);
        let profile = settings.active().expect("active profile");
        assert_eq!(profile.id, "compact-de");
        assert_eq!(profile.locale.as_deref(), Some("de"));
        assert_eq!(profile.roots.len(), 1);
        assert_eq!(profile.domain_roots("audio").len(), 1);
        assert_eq!(profile.domain_roots("menu"), profile.roots.as_slice());
    }

    #[test]
    fn older_schema_is_accepted_and_normalized() {
        let text = r#"
active_profile = "legacy"

[[profiles]]
id = "legacy"
label = "Legacy"
roots = ["C:/Fiesta"]
"#;
        let dir = temp_dir("older");
        let path = dir.join("settings.toml");
        std::fs::write(&path, text).unwrap();
        let settings = Settings::load(&path).unwrap().expect("settings load");
        assert_eq!(settings.schema_version, SCHEMA_VERSION);
        assert_eq!(settings.active().unwrap().id, "legacy");
    }

    #[test]
    fn newer_schema_is_rejected() {
        let dir = temp_dir("newer");
        let path = dir.join("settings.toml");
        std::fs::write(&path, "schema_version = 99\n").unwrap();
        let error = Settings::load(&path).expect_err("newer schema fails");
        assert!(matches!(
            error,
            SettingsError::UnsupportedSchema { found: 99, .. }
        ));
    }

    #[test]
    fn save_load_round_trip_is_atomic_and_outside_the_repo() {
        let dir = temp_dir("round_trip");
        let path = dir.join("settings.toml");
        let settings = sample();
        settings.save(&path).unwrap();
        assert!(path.is_file());
        assert!(!path.with_file_name(".settings.toml.tmp").exists());
        let loaded = Settings::load(&path).unwrap().expect("settings load");
        assert_eq!(loaded.schema_version, SCHEMA_VERSION);
        assert_eq!(loaded, settings);
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("schema_version = 1"));
        assert!(text.contains("active_profile = \"compact-de\""));
    }

    #[test]
    fn settings_path_precedence_is_explicit_then_environment() {
        let explicit = PathBuf::from("explicit.toml");
        let environment = PathBuf::from("environment.toml");
        assert_eq!(
            resolve_settings_path(Some(explicit.clone()), Some(environment.clone()))
                .unwrap()
                .path(),
            explicit
        );
        assert_eq!(
            resolve_settings_path(None, Some(environment.clone()))
                .unwrap()
                .path(),
            environment
        );
    }

    #[test]
    fn root_precedence_is_cli_then_environment_then_profile() {
        let settings = sample();
        let cli = PathBuf::from("cli-root");
        let environment = PathBuf::from("env-root");
        assert!(matches!(
            resolve_root(Some(&cli), Some(&environment), Some(&settings)).unwrap(),
            RootSource::Cli(path) if path == cli
        ));
        assert!(matches!(
            resolve_root(None, Some(&environment), Some(&settings)).unwrap(),
            RootSource::Environment(path) if path == environment
        ));
        assert!(matches!(
            resolve_root(None, None, Some(&settings)).unwrap(),
            RootSource::Profile { id, root } if id == "compact-de" && root == PathBuf::from("<install>/COMPACT/Client")
        ));
        assert_eq!(
            resolve_root(None, None, None).unwrap_err(),
            SettingsError::NoRoot
        );
    }

    #[test]
    fn validation_reports_every_missing_relative_path() {
        let root = temp_dir("validation");
        write(&root, "resmenu/account/LoginBackground.nif");
        let required = [
            Path::new("resmenu/account/LoginBackground.nif"),
            Path::new("resmenu/account/LoginInputPanel.nif"),
            Path::new("resmenu/loading/NowLoading.TGA"),
        ];
        let error = validate_roots(std::slice::from_ref(&root), &required).unwrap_err();
        let SettingsError::MissingFiles { missing, .. } = error else {
            panic!("expected missing files");
        };
        assert_eq!(
            missing,
            vec![
                PathBuf::from("resmenu/account/LoginInputPanel.nif"),
                PathBuf::from("resmenu/loading/NowLoading.TGA"),
            ]
        );
    }

    #[test]
    fn validation_uses_the_ordered_root_list() {
        let first = temp_dir("first");
        let second = temp_dir("second");
        write(&second, "resmenu/account/LoginInputPanel.nif");
        let required = [Path::new("resmenu/account/LoginInputPanel.nif")];
        assert!(validate_roots(&[first, second], &required).is_ok());
    }

    #[test]
    fn missing_root_is_not_a_silent_fallback() {
        let root = temp_dir("gone").join("missing");
        let error = validate_roots(&[root], &[Path::new("resmenu/account/Exit.nif")]).unwrap_err();
        assert!(matches!(error, SettingsError::NotDirectory { .. }));
    }

    #[test]
    fn transient_profile_keeps_metadata_but_replaces_roots() {
        let settings = sample();
        let profile = profile_with_root(settings.active(), Path::new("cli-root"));
        assert_eq!(profile.id, "compact-de");
        assert_eq!(profile.roots, vec![PathBuf::from("cli-root")]);
        assert!(profile.domains.is_empty());
    }
}
