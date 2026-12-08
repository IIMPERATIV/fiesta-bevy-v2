//! Authored font resolution and the menu's typed text style.
//!
//! `FontSet.shn` supplies the styles, `font.ini` the local family list, and
//! the client/OS font files the rasterised face. The chain is client roots,
//! installed OS fonts, then the documented `ressystem\rod.ttf` fallback. The
//! `font.ini` integer flag and the `FS_Size` unit stay marked unproven.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use bevy::prelude::*;
use fiesta_font::{TtfFaceName, ttf_face_names, ttf_face_names_from_table};
use fiesta_links::font::FontStyleLink;
use fiesta_links::{FallbackReason, ValueSource};

use super::assets::{MenuAssetId, MenuAssetMap, ResolvedRelativeAsset};

/// `font.ini` integer flag. The binary stores it as a global boolean; whether
/// it means bold, a file switch or something else is not proven.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnprovenFontFlag(pub i32);

impl UnprovenFontFlag {
    #[allow(dead_code)]
    pub const fn reason(self) -> FallbackReason {
        FallbackReason::FontIniUnproven
    }
}

/// One measured `%s %d` line from `font.ini`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FontIniEntry {
    pub family: String,
    pub flag: UnprovenFontFlag,
}

/// Parsed `font.ini`. Malformed lines are typed errors, not panics.
#[derive(Clone, Debug, Default)]
pub struct FontIni {
    pub entries: Vec<FontIniEntry>,
    pub errors: Vec<String>,
}

impl FontIni {
    pub fn flags_for(&self, family: &str) -> Vec<UnprovenFontFlag> {
        let family = normalize_family(family).to_ascii_lowercase();
        self.entries
            .iter()
            .filter(|entry| entry.family.to_ascii_lowercase() == family)
            .map(|entry| entry.flag)
            .collect()
    }
}

/// The client converter at `0x403C80` replaces `#` with a space. The same
/// normalization is applied to `FontSet.FS_FontName` and `font.ini` names.
pub fn normalize_family(name: &str) -> String {
    name.replace('#', " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Parses the measured `%s %d` form. A missing integer is a typed error.
pub fn parse_font_ini(text: &str) -> FontIni {
    let mut ini = FontIni::default();
    for (index, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let mut parts = line.split_whitespace();
        let Some(name) = parts.next() else {
            continue;
        };
        let Some(flag) = parts.next() else {
            ini.errors
                .push(format!("font.ini line {}: missing integer", index + 1));
            continue;
        };
        let Ok(flag) = flag.parse::<i32>() else {
            ini.errors.push(format!(
                "font.ini line {}: '{flag}' is not an integer",
                index + 1
            ));
            continue;
        };
        ini.entries.push(FontIniEntry {
            family: normalize_family(name),
            flag: UnprovenFontFlag(flag),
        });
    }
    ini
}

/// Where the rasterised face came from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FontResolutionSource {
    ClientRoot {
        path: PathBuf,
        root: PathBuf,
        root_index: usize,
    },
    OsFont {
        path: PathBuf,
    },
    RodFallback {
        path: PathBuf,
        reason: FallbackReason,
    },
    DefaultFont {
        reason: FallbackReason,
    },
}

impl FontResolutionSource {
    pub fn fallback_reason(&self) -> Option<FallbackReason> {
        match self {
            Self::RodFallback { reason, .. } | Self::DefaultFont { reason } => Some(*reason),
            _ => None,
        }
    }

    pub fn describe(&self) -> String {
        match self {
            Self::ClientRoot {
                path, root_index, ..
            } => format!("client root {root_index}: {}", path.display()),
            Self::OsFont { path } => format!("os font: {}", path.display()),
            Self::RodFallback { path, .. } => format!("rod fallback: {}", path.display()),
            Self::DefaultFont { .. } => "default font".to_string(),
        }
    }
}

/// `FS_Outline` has no equivalent in the Bevy text path. A requested outline
/// stays visible as an unsupported visual fallback.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutlineSupport {
    NotRequested,
    Unsupported { reason: FallbackReason },
}

/// One authored style with its resolved file, handle and fallbacks.
#[derive(Clone, Debug)]
pub struct ResolvedFontStyle {
    pub link: FontStyleLink,
    pub family: String,
    pub file: Option<PathBuf>,
    pub source: FontResolutionSource,
    pub handle: Option<Handle<Font>>,
    pub ini_flags: Vec<UnprovenFontFlag>,
    /// Raw `FS_Size` used as pixels with the marked `FONT_INI_UNPROVEN` unit.
    pub size: ValueSource<f32>,
    pub outline: OutlineSupport,
}

impl ResolvedFontStyle {
    #[allow(dead_code)]
    pub fn color(&self) -> Color {
        Color::srgb_u8(self.link.color[0], self.link.color[1], self.link.color[2])
    }

    #[allow(dead_code)]
    pub fn fallback_reason(&self) -> Option<FallbackReason> {
        self.source.fallback_reason()
    }
}

/// The measured client default UI font. `0x403C20` sets the UI descriptor to
/// `verdanab`, height 14 and weight 400. The login input is not one of the two
/// `FontSet` contexts, so this descriptor is the marked fallback for it.
pub const UI_FONT_FACE: &str = "verdanab";
pub const UI_FONT_ALIAS: &str = "Verdana Bold";
pub const UI_FONT_SIZE: ValueSource<f32> = ValueSource::Measured {
    value: 14.0,
    evidence: "client 0x403C20: face verdanab, height 14, weight 400",
};

/// One resolved client UI font descriptor.
#[derive(Clone, Debug)]
pub struct ClientUiFont {
    pub family: String,
    pub size: ValueSource<f32>,
    pub weight: FontWeight,
    pub italic: bool,
    pub color: Color,
    pub file: Option<PathBuf>,
    pub source: FontResolutionSource,
    pub handle: Option<Handle<Font>>,
    pub ini_flag: Option<UnprovenFontFlag>,
}

/// The resolved menu font set.
#[derive(Resource, Default)]
pub struct FontLibrary {
    pub styles: Vec<ResolvedFontStyle>,
    pub ui: Option<ClientUiFont>,
    pub ini: FontIni,
    pub errors: Vec<String>,
}

impl FontLibrary {
    pub fn style(&self, index: &str) -> Option<&ResolvedFontStyle> {
        self.styles
            .iter()
            .find(|style| style.link.index.eq_ignore_ascii_case(index))
    }

    /// The requested style, or the first authored style as a marked fallback.
    pub fn style_or_fallback(&self, index: &str) -> Option<&ResolvedFontStyle> {
        self.style(index).or_else(|| self.styles.first())
    }

    /// The Bevy text style for one `FS_Index`. A missing style uses the
    /// default font and size; a missing file uses the default font with the
    /// authored size. Both are visible fallbacks, never blank text.
    pub fn text_font(&self, index: &str) -> TextFont {
        let Some(style) = self.style_or_fallback(index) else {
            return TextFont::default();
        };
        let mut font = TextFont::default();
        if let Some(handle) = &style.handle {
            font.font = FontSource::Handle(handle.clone());
        }
        let size = style.size.value();
        if size > 0.0 {
            font.font_size = FontSize::Px(size);
        }
        if style.link.bold {
            font.weight = FontWeight::BOLD;
        }
        if style.link.italic {
            font.style = FontStyle::Italic;
        }
        font
    }

    #[allow(dead_code)]
    pub fn color(&self, index: &str) -> Color {
        self.style_or_fallback(index)
            .map(ResolvedFontStyle::color)
            .unwrap_or(Color::WHITE)
    }

    /// The measured client default UI font for the login fields and the
    /// startup diagnostic. If it did not resolve, the `FS_GM` style is the
    /// marked fallback; a missing style falls back to Bevy's default font.
    pub fn ui_text_font(&self) -> TextFont {
        let Some(ui) = &self.ui else {
            return self.text_font(UI_FALLBACK_STYLE);
        };
        let mut font = TextFont::default();
        if let Some(handle) = &ui.handle {
            font.font = FontSource::Handle(handle.clone());
        }
        let size = ui.size.value();
        if size > 0.0 {
            font.font_size = FontSize::Px(size);
        }
        font.weight = ui.weight;
        if ui.italic {
            font.style = FontStyle::Italic;
        }
        font
    }

    pub fn ui_color(&self) -> Color {
        self.ui.as_ref().map(|ui| ui.color).unwrap_or(Color::WHITE)
    }

    #[allow(dead_code)]
    pub fn fallback_reason(&self) -> Option<FallbackReason> {
        self.styles
            .iter()
            .find_map(ResolvedFontStyle::fallback_reason)
            .or_else(|| {
                self.styles
                    .is_empty()
                    .then_some(FallbackReason::FontIniUnproven)
            })
    }

    fn trace(&self) {
        println!(
            "font: styles={} ini_entries={} errors={}",
            self.styles.len(),
            self.ini.entries.len(),
            self.errors.len()
        );
        for style in &self.styles {
            println!(
                "font: {} family='{}' size={:.0} ({:?}) file={} source={} bold={} italic={} outline={:?} ini_flags={:?}",
                style.link.index,
                style.family,
                style.size.value(),
                style.size,
                style
                    .file
                    .as_ref()
                    .map(|path| path.display().to_string())
                    .unwrap_or_else(|| "-".to_string()),
                style.source.describe(),
                style.link.bold,
                style.link.italic,
                style.outline,
                style.ini_flags
            );
        }
        if let Some(ui) = &self.ui {
            println!(
                "font: UI family='{}' size={:.0} ({:?}) file={} source={} weight={:?} italic={} ini_flag={:?}",
                ui.family,
                ui.size.value(),
                ui.size,
                ui.file
                    .as_ref()
                    .map(|path| path.display().to_string())
                    .unwrap_or_else(|| "-".to_string()),
                ui.source.describe(),
                ui.weight,
                ui.italic,
                ui.ini_flag
            );
        }
    }
}

/// Fallback style when the measured client UI font cannot be resolved.
const UI_FALLBACK_STYLE: &str = "FS_GM";

/// One installed OS font file and the faces in its `name` table.
#[derive(Clone, Debug)]
struct OsFontFace {
    path: PathBuf,
    faces: Vec<TtfFaceName>,
}

/// The typed client/OS/fallback chain for one family.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FontFileResolution {
    Client(ResolvedRelativeAsset),
    Os(PathBuf),
    Rod(PathBuf),
    Default,
}

impl FontFileResolution {
    pub fn path(&self) -> Option<&Path> {
        match self {
            Self::Client(asset) => Some(&asset.path),
            Self::Os(path) | Self::Rod(path) => Some(path),
            Self::Default => None,
        }
    }

    pub fn source(&self) -> FontResolutionSource {
        match self {
            Self::Client(asset) => FontResolutionSource::ClientRoot {
                path: asset.path.clone(),
                root: asset.root.clone(),
                root_index: asset.root_index,
            },
            Self::Os(path) => FontResolutionSource::OsFont { path: path.clone() },
            Self::Rod(path) => FontResolutionSource::RodFallback {
                path: path.clone(),
                reason: FallbackReason::FontIniUnproven,
            },
            Self::Default => FontResolutionSource::DefaultFont {
                reason: FallbackReason::FontIniUnproven,
            },
        }
    }

    #[allow(dead_code)]
    pub fn fallback_reason(&self) -> Option<FallbackReason> {
        match self {
            Self::Rod(_) | Self::Default => Some(FallbackReason::FontIniUnproven),
            _ => None,
        }
    }
}

/// The resolver owns the OS scan so a family lookup never re-reads the font
/// folder. The scan is lazy from `FontLibrary::load` when styles exist.
pub struct FontResolver<'a> {
    assets: &'a MenuAssetMap,
    os_faces: Vec<OsFontFace>,
}

impl<'a> FontResolver<'a> {
    fn with_os_faces(assets: &'a MenuAssetMap, os_faces: Vec<OsFontFace>) -> Self {
        Self { assets, os_faces }
    }

    pub fn resolve(&self, family: &str) -> FontFileResolution {
        let family = normalize_family(family);
        if family.is_empty() {
            return FontFileResolution::Default;
        }
        if let Some(asset) = self.assets.resolve_font_family(&family) {
            return FontFileResolution::Client(asset);
        }
        if let Some(face) = self.os_face(&family) {
            return FontFileResolution::Os(face.path.clone());
        }
        if let Ok(asset) = self.assets.resolve(MenuAssetId::FontRod) {
            return FontFileResolution::Rod(asset.path);
        }
        FontFileResolution::Default
    }

    fn os_face(&self, family: &str) -> Option<&OsFontFace> {
        self.os_faces.iter().find(|candidate| {
            candidate
                .faces
                .iter()
                .any(|face| face_matches(family, face))
        })
    }
}

/// Exact family, family+subfamily, or a requested name that starts with the
/// family and contains every subfamily token. The last form covers authored
/// names such as `Lucida Sans Demibold Italic` against a `Lucida Sans` face
/// with the subfamily `Demibold Italic`.
pub fn face_matches(requested: &str, face: &TtfFaceName) -> bool {
    let requested = normalize_family(requested).to_ascii_lowercase();
    if requested.is_empty() {
        return false;
    }
    let family = normalize_family(&face.family).to_ascii_lowercase();
    let subfamily = normalize_family(&face.subfamily).to_ascii_lowercase();
    if requested == family {
        return true;
    }
    let full = if subfamily.is_empty() {
        family.clone()
    } else {
        format!("{family} {subfamily}")
    };
    if requested == full {
        return true;
    }
    let Some(rest) = requested.strip_prefix(&family) else {
        return false;
    };
    let rest = rest.trim();
    if rest.is_empty() || subfamily.is_empty() {
        return false;
    }
    subfamily
        .split_whitespace()
        .all(|token| rest.split_whitespace().any(|part| part == token))
}

/// The Windows font folders. The local user folder is checked as well.
pub fn os_font_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(windir) = std::env::var_os("WINDIR") {
        dirs.push(PathBuf::from(windir).join("Fonts"));
    } else if cfg!(windows) {
        dirs.push(PathBuf::from("C:/Windows/Fonts"));
    }
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        dirs.push(PathBuf::from(local).join("Microsoft/Windows/Fonts"));
    }
    dirs
}

fn scan_os_fonts(dirs: &[PathBuf]) -> Vec<OsFontFace> {
    let mut out = Vec::new();
    for dir in dirs {
        let Ok(entries) = std::fs::read_dir(dir) else {
            continue;
        };
        let mut paths: Vec<PathBuf> = entries
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| is_font_file(path))
            .collect();
        paths.sort();
        for path in paths {
            let faces = read_face_names(&path);
            if !faces.is_empty() {
                out.push(OsFontFace { path, faces });
            }
        }
    }
    out
}

fn is_font_file(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            extension.eq_ignore_ascii_case("ttf") || extension.eq_ignore_ascii_case("otf")
        })
}

/// Reads only the TTF table directory and `name` table, never the whole font.
fn read_face_names(path: &Path) -> Vec<TtfFaceName> {
    let Ok(mut file) = File::open(path) else {
        return Vec::new();
    };
    let mut header = [0u8; 12];
    if file.read_exact(&mut header).is_err() {
        return Vec::new();
    }
    if &header[0..4] == b"ttcf" {
        return Vec::new();
    }
    let num_tables = u16::from_be_bytes([header[4], header[5]]) as usize;
    if num_tables == 0 || num_tables > 4096 {
        return Vec::new();
    }
    let mut directory = vec![0u8; num_tables * 16];
    if file.read_exact(&mut directory).is_err() {
        return Vec::new();
    }
    for index in 0..num_tables {
        let record = &directory[index * 16..(index + 1) * 16];
        if &record[0..4] != b"name" {
            continue;
        }
        let offset = u32::from_be_bytes(record[8..12].try_into().unwrap()) as u64;
        let length = u32::from_be_bytes(record[12..16].try_into().unwrap()) as usize;
        if length == 0 || length > 2_000_000 {
            return Vec::new();
        }
        if file.seek(SeekFrom::Start(offset)).is_err() {
            return Vec::new();
        }
        let mut table = vec![0u8; length];
        if file.read_exact(&mut table).is_err() {
            return Vec::new();
        }
        return ttf_face_names_from_table(&table);
    }
    Vec::new()
}

fn load_font_handle(path: &Path, fonts: &mut Assets<Font>) -> Option<Handle<Font>> {
    let bytes = std::fs::read(path).ok()?;
    if ttf_face_names(&bytes).is_empty() {
        return None;
    }
    Some(fonts.add(Font::from_bytes(bytes)))
}

fn load_font_set(assets: &MenuAssetMap, errors: &mut Vec<String>) -> Vec<FontStyleLink> {
    let asset = match assets.resolve(MenuAssetId::FontSet) {
        Ok(asset) => asset,
        Err(error) => {
            errors.push(error.to_string());
            return Vec::new();
        }
    };
    let data = match std::fs::read(&asset.path) {
        Ok(data) => data,
        Err(error) => {
            errors.push(format!("{}: {error}", asset.path.display()));
            return Vec::new();
        }
    };
    let table = match fiesta_shn::parse_shn(&data, "FontSet") {
        Ok(table) => table,
        Err(error) => {
            errors.push(format!("{}: {error}", asset.path.display()));
            return Vec::new();
        }
    };
    fiesta_links::font::styles(&table)
}

fn load_font_ini(assets: &MenuAssetMap, errors: &mut Vec<String>) -> FontIni {
    let asset = match assets.resolve(MenuAssetId::FontIni) {
        Ok(asset) => asset,
        Err(error) => {
            errors.push(error.to_string());
            return FontIni::default();
        }
    };
    let bytes = match std::fs::read(&asset.path) {
        Ok(bytes) => bytes,
        Err(error) => {
            errors.push(format!("{}: {error}", asset.path.display()));
            return FontIni::default();
        }
    };
    let mut ini = parse_font_ini(&String::from_utf8_lossy(&bytes));
    errors.append(&mut ini.errors);
    ini
}

fn style_size(link: &FontStyleLink) -> ValueSource<f32> {
    ValueSource::Fallback {
        value: link.size as f32,
        reason: FallbackReason::FontIniUnproven,
    }
}

fn outline_support(link: &FontStyleLink) -> OutlineSupport {
    if link.outline {
        OutlineSupport::Unsupported {
            reason: FallbackReason::VisualSignoffOpen,
        }
    } else {
        OutlineSupport::NotRequested
    }
}

fn resolve_style(
    link: &FontStyleLink,
    ini: &FontIni,
    resolver: &FontResolver<'_>,
    fonts: &mut Assets<Font>,
) -> ResolvedFontStyle {
    let family = normalize_family(&link.family);
    let resolution = resolver.resolve(&family);
    let mut file = resolution.path().map(Path::to_path_buf);
    let handle = file
        .as_deref()
        .and_then(|path| load_font_handle(path, fonts));
    let mut source = resolution.source();
    if handle.is_none() {
        file = None;
        source = FontResolutionSource::DefaultFont {
            reason: FallbackReason::FontIniUnproven,
        };
    }
    ResolvedFontStyle {
        link: link.clone(),
        family: family.clone(),
        file,
        source,
        handle,
        ini_flags: ini.flags_for(&family),
        size: style_size(link),
        outline: outline_support(link),
    }
}

fn ui_flag(ini: &FontIni) -> Option<UnprovenFontFlag> {
    ini.entries
        .iter()
        .find(|entry| entry.flag.0 != 0)
        .map(|entry| entry.flag)
        .or_else(|| ini.entries.first().map(|entry| entry.flag))
}

fn resolve_ui_font(
    ini: &FontIni,
    resolver: &FontResolver<'_>,
    fonts: &mut Assets<Font>,
) -> ClientUiFont {
    let resolution = resolver.resolve(UI_FONT_ALIAS);
    let mut file = resolution.path().map(Path::to_path_buf);
    let handle = file
        .as_deref()
        .and_then(|path| load_font_handle(path, fonts));
    let mut source = resolution.source();
    if handle.is_none() {
        file = None;
        source = FontResolutionSource::DefaultFont {
            reason: FallbackReason::FontIniUnproven,
        };
    }
    let ini_flag = ui_flag(ini);
    ClientUiFont {
        family: UI_FONT_FACE.to_owned(),
        size: UI_FONT_SIZE,
        weight: FontWeight::NORMAL,
        italic: false,
        color: Color::BLACK,
        file,
        source,
        handle,
        ini_flag,
    }
}

impl FontLibrary {
    pub fn load(assets: &MenuAssetMap, fonts: &mut Assets<Font>) -> Self {
        let mut errors = Vec::new();
        let ini = load_font_ini(assets, &mut errors);
        let links = load_font_set(assets, &mut errors);
        let os_faces = if links.is_empty() {
            Vec::new()
        } else {
            scan_os_fonts(&os_font_dirs())
        };
        Self::finish(assets, ini, links, os_faces, fonts, errors)
    }

    fn finish(
        assets: &MenuAssetMap,
        ini: FontIni,
        links: Vec<FontStyleLink>,
        os_faces: Vec<OsFontFace>,
        fonts: &mut Assets<Font>,
        mut errors: Vec<String>,
    ) -> Self {
        let resolver = FontResolver::with_os_faces(assets, os_faces);
        let mut styles = Vec::with_capacity(links.len());
        for link in &links {
            let style = resolve_style(link, &ini, &resolver, fonts);
            if style.handle.is_none() {
                errors.push(format!(
                    "font style {}: no readable font file; the default font is the marked fallback",
                    link.index
                ));
            }
            styles.push(style);
        }
        let ui = resolve_ui_font(&ini, &resolver, fonts);
        if ui.handle.is_none() {
            errors.push(
                "font UI: no readable client UI font; the default font is the marked fallback"
                    .to_string(),
            );
        }
        let library = Self {
            styles,
            ui: Some(ui),
            ini,
            errors,
        };
        if std::env::var_os("MENU_FONT_TRACE").is_some() {
            library.trace();
        }
        library
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::assets::MenuProfile;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static NEXT: AtomicUsize = AtomicUsize::new(0);

    fn temp_root() -> PathBuf {
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("fiesta_menu_font_{}_{id}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        path
    }

    fn write_font(root: &Path, family: &str) {
        let dir = Path::new(MenuAssetId::FontSet.relative_path())
            .parent()
            .expect("FontSet has a parent");
        let path = root.join(dir).join(format!("{family}.ttf"));
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, b"x").unwrap();
    }

    fn map(root: PathBuf) -> MenuAssetMap {
        MenuAssetMap::from_profile(&MenuProfile::default_from_roots(vec![root]))
    }

    fn style(index: &str, family: &str, size: u32, outline: bool) -> FontStyleLink {
        FontStyleLink {
            index: index.to_owned(),
            family: family.to_owned(),
            size,
            bold: false,
            italic: false,
            outline,
            color: [0, 0, 0],
        }
    }

    #[test]
    fn font_ini_uses_the_measured_form_and_marks_the_flag() {
        let ini = parse_font_ini("verdana 1\r\nverdana 0\r\nMS#Gothic 0\n");
        assert_eq!(ini.entries.len(), 3);
        assert_eq!(ini.entries[0].family, "verdana");
        assert_eq!(ini.entries[0].flag, UnprovenFontFlag(1));
        assert_eq!(
            ini.entries[0].flag.reason(),
            FallbackReason::FontIniUnproven
        );
        assert_eq!(ini.entries[2].family, "MS Gothic");
        assert!(ini.errors.is_empty());
        assert_eq!(ini.flags_for("MS Gothic"), vec![UnprovenFontFlag(0)]);
    }

    #[test]
    fn malformed_font_ini_line_is_a_typed_error() {
        let ini = parse_font_ini("verdana\n");
        assert!(ini.entries.is_empty());
        assert_eq!(ini.errors.len(), 1);
        assert!(ini.errors[0].contains("missing integer"));
    }

    #[test]
    fn family_normalization_uses_the_client_hash_rule() {
        assert_eq!(normalize_family("MS#Gothic"), "MS Gothic");
        assert_eq!(normalize_family("  Lucida   Sans  "), "Lucida Sans");
    }

    #[test]
    fn faces_match_family_and_subfamily() {
        let lucida = TtfFaceName {
            family: "Lucida Sans".into(),
            subfamily: "Demibold Italic".into(),
        };
        assert!(face_matches("Lucida Sans Demibold Italic", &lucida));
        assert!(face_matches("Lucida Sans", &lucida));
        assert!(!face_matches("Lucida Console", &lucida));
        let verdana = TtfFaceName {
            family: "Verdana".into(),
            subfamily: "Regular".into(),
        };
        assert!(face_matches("verdana", &verdana));
    }

    #[test]
    fn client_fonts_follow_root_order() {
        let first = temp_root();
        let second = temp_root();
        write_font(&second, "verdana");
        let assets = MenuAssetMap::from_profile(&MenuProfile::default_from_roots(vec![
            first.clone(),
            second,
        ]));
        let resolver = FontResolver::with_os_faces(&assets, Vec::new());
        match resolver.resolve("verdana") {
            FontFileResolution::Client(asset) => assert_eq!(asset.root_index, 1),
            other => panic!("expected client font, got {other:?}"),
        }
        write_font(&first, "verdana");
        match resolver.resolve("verdana") {
            FontFileResolution::Client(asset) => assert_eq!(asset.root_index, 0),
            other => panic!("expected first client font, got {other:?}"),
        }
    }

    #[test]
    fn os_fonts_match_family_and_subfamily() {
        let assets = map(temp_root());
        let resolver = FontResolver::with_os_faces(
            &assets,
            vec![OsFontFace {
                path: PathBuf::from("os/lsansdi.ttf"),
                faces: vec![TtfFaceName {
                    family: "Lucida Sans".into(),
                    subfamily: "Demibold Italic".into(),
                }],
            }],
        );
        match resolver.resolve("Lucida Sans Demibold Italic") {
            FontFileResolution::Os(path) => assert_eq!(path, PathBuf::from("os/lsansdi.ttf")),
            other => panic!("expected OS font, got {other:?}"),
        }
    }

    #[test]
    fn rod_ttf_is_the_marked_fallback() {
        let root = temp_root();
        write_font(&root, "rod");
        let assets = map(root);
        let resolver = FontResolver::with_os_faces(&assets, Vec::new());
        let resolution = resolver.resolve("verdana");
        assert_eq!(
            resolution.fallback_reason(),
            Some(FallbackReason::FontIniUnproven)
        );
        match resolution.source() {
            FontResolutionSource::RodFallback { reason, .. } => {
                assert_eq!(reason, FallbackReason::FontIniUnproven);
            }
            other => panic!("expected rod fallback, got {other:?}"),
        }
    }

    #[test]
    fn missing_font_is_the_marked_default_fallback() {
        let assets = map(temp_root());
        let resolver = FontResolver::with_os_faces(&assets, Vec::new());
        let resolution = resolver.resolve("verdana");
        assert_eq!(
            resolution.fallback_reason(),
            Some(FallbackReason::FontIniUnproven)
        );
        assert!(matches!(
            resolution.source(),
            FontResolutionSource::DefaultFont { .. }
        ));
    }

    #[test]
    fn size_and_outline_keep_their_fallback_reasons() {
        let link = style("FS_NamePanel", "verdana", 25, true);
        match style_size(&link) {
            ValueSource::Fallback { value, reason } => {
                assert!((value - 25.0).abs() < 1.0e-6);
                assert_eq!(reason, FallbackReason::FontIniUnproven);
            }
            _ => panic!("FS_Size must be a marked fallback"),
        }
        assert_eq!(
            outline_support(&link),
            OutlineSupport::Unsupported {
                reason: FallbackReason::VisualSignoffOpen
            }
        );
        assert_eq!(
            outline_support(&style("FS_GM", "verdana", 18, false)),
            OutlineSupport::NotRequested
        );
    }

    #[test]
    fn text_font_applies_authored_family_size_weight_and_style() {
        let library = FontLibrary {
            styles: vec![ResolvedFontStyle {
                link: FontStyleLink {
                    index: "FS_NamePanel".into(),
                    family: "verdana".into(),
                    size: 25,
                    bold: true,
                    italic: true,
                    outline: false,
                    color: [10, 20, 30],
                },
                family: "verdana".into(),
                file: None,
                source: FontResolutionSource::DefaultFont {
                    reason: FallbackReason::FontIniUnproven,
                },
                handle: None,
                ini_flags: vec![UnprovenFontFlag(1)],
                size: ValueSource::Fallback {
                    value: 25.0,
                    reason: FallbackReason::FontIniUnproven,
                },
                outline: OutlineSupport::NotRequested,
            }],
            ..default()
        };
        let font = library.text_font("FS_NamePanel");
        assert_eq!(font.font_size, FontSize::Px(25.0));
        assert_eq!(font.weight, FontWeight::BOLD);
        assert_eq!(font.style, FontStyle::Italic);
        assert!(matches!(font.font, FontSource::Handle(_)));
        assert_eq!(library.color("FS_NamePanel"), Color::srgb_u8(10, 20, 30));
        assert_eq!(
            library.fallback_reason(),
            Some(FallbackReason::FontIniUnproven)
        );
    }

    #[test]
    fn missing_style_uses_the_visible_default_font() {
        let library = FontLibrary::default();
        let font = library.text_font("FS_Unknown");
        assert_eq!(font, TextFont::default());
        assert_eq!(library.color("FS_Unknown"), Color::WHITE);
    }

    #[test]
    fn ui_font_uses_the_measured_client_descriptor() {
        let library = FontLibrary {
            ui: Some(ClientUiFont {
                family: UI_FONT_FACE.to_owned(),
                size: UI_FONT_SIZE,
                weight: FontWeight::NORMAL,
                italic: false,
                color: Color::BLACK,
                file: None,
                source: FontResolutionSource::DefaultFont {
                    reason: FallbackReason::FontIniUnproven,
                },
                handle: None,
                ini_flag: Some(UnprovenFontFlag(1)),
            }),
            ..default()
        };
        let font = library.ui_text_font();
        assert_eq!(font.font_size, FontSize::Px(14.0));
        assert_eq!(font.weight, FontWeight::NORMAL);
        assert_eq!(library.ui_color(), Color::BLACK);
        match UI_FONT_SIZE {
            ValueSource::Measured { value, evidence } => {
                assert!((value - 14.0).abs() < 1.0e-6);
                assert!(evidence.contains("0x403C20"));
            }
            _ => panic!("client UI size must be measured"),
        }
    }

    #[test]
    fn first_nonzero_font_ini_flag_selects_the_ui_font() {
        let ini = parse_font_ini("verdana 0\nverdana 1\nverdana 0\n");
        assert_eq!(ui_flag(&ini), Some(UnprovenFontFlag(1)));
        let zero = parse_font_ini("verdana 0\n");
        assert_eq!(ui_flag(&zero), Some(UnprovenFontFlag(0)));
        assert_eq!(ui_flag(&FontIni::default()), None);
    }

    #[test]
    fn missing_ui_font_falls_back_to_the_system_style() {
        let library = FontLibrary {
            styles: vec![ResolvedFontStyle {
                link: style("FS_GM", "Lucida Sans Demibold Italic", 18, false),
                family: "Lucida Sans Demibold Italic".into(),
                file: None,
                source: FontResolutionSource::DefaultFont {
                    reason: FallbackReason::FontIniUnproven,
                },
                handle: None,
                ini_flags: Vec::new(),
                size: ValueSource::Fallback {
                    value: 18.0,
                    reason: FallbackReason::FontIniUnproven,
                },
                outline: OutlineSupport::NotRequested,
            }],
            ..default()
        };
        let font = library.ui_text_font();
        assert_eq!(font.font_size, FontSize::Px(18.0));
    }
}
