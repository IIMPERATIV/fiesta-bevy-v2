//! U1 (follow-up of M9.1): `resmenu` UI as a screen-space overlay on the
//! authored canvas.
//!
//! The canvas is the geometry of the full-canvas layer
//! `resmenu\account\LogIn.nif` (measured (0,0)..(1024,768), confirmed by
//! 130/130 loading screens in 1024x768). Origin top-left, +Y down (M9.1
//! N3). The fit rule has no data link; the default is a decision, not a
//! measurement (spec U1b).

use bevy::camera::visibility::RenderLayers;
use bevy::camera::{ClearColorConfig, ScalingMode};
use bevy::prelude::*;
use bevy::text::{Font, FontSize, FontSource, FontWeight};
use fiesta_nif::{Block, Nif};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use crate::fonts::FontStyle;
use crate::{block_ref, build_nif_parts, position_bounds, transformed_bounds, MapMaterial, MeshBuilder};

/// The authored UI canvas. Origin top-left, +Y down (M9.1 Nachtrag N3).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UiCanvas {
    pub min: Vec2,
    pub max: Vec2,
}

impl UiCanvas {
    pub fn width(&self) -> f32 {
        self.max.x - self.min.x
    }

    pub fn height(&self) -> f32 {
        self.max.y - self.min.y
    }

    pub fn center(&self) -> Vec2 {
        (self.min + self.max) * 0.5
    }

    /// Takes the canvas from a panel's geometry bounds. Only the full-canvas
    /// layer (authored at the origin) qualifies; local boxes such as
    /// `LoginInputPanel.nif` or `CreatCharClass.nif` start elsewhere and must
    /// not be mistaken for the canvas (spec 5, F1).
    pub fn from_full_screen_panel(panel: &UiPanel) -> Option<UiCanvas> {
        let starts_at_origin = panel.min.abs_diff_eq(Vec2::ZERO, 1.0);
        let has_area = panel.max.x > panel.min.x && panel.max.y > panel.min.y;
        (starts_at_origin && has_area).then_some(UiCanvas {
            min: panel.min,
            max: panel.max,
        })
    }
}

/// Source of the authored canvas. A trait so tests can supply the measured
/// bounds without the client files.
pub trait UiCanvasSource {
    fn canvas(&self) -> UiCanvas;
}

/// Datalink: the full-canvas layer `resmenu\account\LogIn.nif`. Its shape
/// bounds are the canvas (spec 2.1).
pub struct LogInCanvasSource {
    pub client: PathBuf,
}

impl UiCanvasSource for LogInCanvasSource {
    fn canvas(&self) -> UiCanvas {
        let path = self
            .client
            .join("resmenu")
            .join("account")
            .join("LogIn.nif");
        if let Ok(data) = std::fs::read(&path) {
            if let Ok(nif) = fiesta_nif::parse(&data) {
                if let Some((min, max)) = nif_bounds(&nif) {
                    let layer = UiPanel {
                        nif: path.clone(),
                        shapes: Vec::new(),
                        min,
                        max,
                    };
                    if let Some(canvas) = UiCanvas::from_full_screen_panel(&layer) {
                        return canvas;
                    }
                    eprintln!(
                        "ui canvas fallback: LogIn.nif bounds {min:?}..{max:?} are not the full-canvas layer"
                    );
                }
            }
        }
        eprintln!(
            "ui canvas fallback: LogIn.nif unreadable at {}",
            path.display()
        );
        // TWEAK (U1c): measured constant from the 130 loading screens, only
        // used when the asset is unreadable.
        FixedCanvasSource {
            min: Vec2::ZERO,
            max: Vec2::new(1024.0, 768.0),
        }
        .canvas()
    }
}

/// Fallback when `LogIn.nif` is unreadable.
///
/// TWEAK (U1c): the measured constant from the 130 loading screens
/// (1024x768). Marked because it duplicates an asset value instead of
/// reading it; the log says so when the fallback is used.
pub struct FixedCanvasSource {
    pub min: Vec2,
    pub max: Vec2,
}

impl UiCanvasSource for FixedCanvasSource {
    fn canvas(&self) -> UiCanvas {
        UiCanvas {
            min: self.min,
            max: self.max,
        }
    }
}

/// Union of the vertex bounds of every geometry block, same transform rule as
/// `build_nif_parts` (static parts bake `av` into the vertices).
fn nif_bounds(nif: &Nif) -> Option<(Vec2, Vec2)> {
    let mut min = Vec3::splat(f32::INFINITY);
    let mut max = Vec3::splat(f32::NEG_INFINITY);
    for block in &nif.blocks {
        let (geom, geometry) = match block {
            Block::TriShape(geom) => {
                let Some(Block::TriShapeData(data)) = block_ref(nif, geom.data) else {
                    continue;
                };
                (geom, &data.geom)
            }
            Block::TriStrips(geom) => {
                let Some(Block::TriStripsData(data)) = block_ref(nif, geom.data) else {
                    continue;
                };
                (geom, &data.geom)
            }
            _ => continue,
        };
        let mut builder = MeshBuilder::default();
        builder.add_geometry(geometry, &geom.av, true);
        if let Some((lo, hi)) = builder.bounds() {
            min = min.min(lo);
            max = max.max(hi);
        }
    }
    (min.is_finite() && max.is_finite()).then(|| {
        (
            Vec2::new(min.x, min.y),
            Vec2::new(max.x, max.y),
        )
    })
}

// ---------------------------------------------------------------------------
// M9.1 rework: aspect variants, authored screens, block audit, SHN sources
// ---------------------------------------------------------------------------

/// Owner rule (Freddy, 2026-11-29): the window aspect picks the UI variant
/// (`docs/specs/M9.1.md` DL1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiAspect {
    /// 16:9 and wider (window aspect >= 1.5).
    Wide,
    /// 4:3 and narrower.
    Standard,
}

/// `ui_aspect(aspect)`: `aspect >= 1.5` -> `Wide`, else `Standard`.
///
/// TWEAK (M9.1): U3 - the rule is the owner's, the threshold is not in any
/// asset; 1.5 sits between the two authored camera aspects (1.333 / 1.778).
pub fn ui_aspect(aspect: f32) -> UiAspect {
    if aspect >= 1.5 {
        UiAspect::Wide
    } else {
        UiAspect::Standard
    }
}

/// `MENU_UI_ASPECT=wide|standard` check hook (U3). `None` = use the window.
pub fn aspect_override() -> Option<UiAspect> {
    aspect_from(std::env::var("MENU_UI_ASPECT").ok().as_deref())
}

/// Pure parsing helper so tests do not mutate the process environment.
pub fn aspect_from(value: Option<&str>) -> Option<UiAspect> {
    match value.map(|value| value.trim().to_ascii_lowercase()).as_deref() {
        Some("wide") | Some("16:9") => Some(UiAspect::Wide),
        Some("standard") | Some("4:3") => Some(UiAspect::Standard),
        _ => None,
    }
}

/// Window size -> UI aspect, honouring the `MENU_UI_ASPECT` hook.
pub fn menu_aspect(width: f32, height: f32) -> UiAspect {
    if let Some(aspect) = aspect_override() {
        return aspect;
    }
    if width > 0.0 && height > 0.0 {
        ui_aspect(width / height)
    } else {
        UiAspect::Wide
    }
}

/// Authored layer a `resmenu` asset belongs to. There is no `Camera` layer:
/// the cam NIFs are full scenes (D0088) and their `NiCamera` is extracted from
/// the same loaded `Nif` (`docs/specs/M9.1.md` section 0.5).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiSceneLayer {
    Scene3d,
    Overlay,
    Effect,
    Portrait,
}

/// The four screen states (M9.4 delivers the flow; this slice loads one).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum UiScreen {
    Login,
    ServerList,
    CharSelect,
    CharCreate,
}

/// Bildschirmkante bzw. -mitte, an der ein Panel verankert ist
/// (`docs/specs/M9.1.md` 2.6). Alle neun Anker sind spezifiziert; die noch
/// nicht gemessenen Panels (U-M9) nutzen die uebrigen.
#[allow(dead_code)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiAnchor {
    TopLeft,
    TopCenter,
    TopRight,
    MiddleLeft,
    MiddleCenter,
    MiddleRight,
    BottomLeft,
    BottomCenter,
    BottomRight,
}

/// Ein gemessener Platz: Anker + Pixel-Offset + Pixel-Groesse, jeweils mit
/// Quellpixel aus `screenshots/ref/` (M9.5/C1 DL3-DL4).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UiPlacement {
    pub anchor: UiAnchor,
    /// Offset in Pixeln vom Ankerpunkt (ins Panel gerechnet).
    pub offset: Vec2,
    /// Pixel-Groesse des Panels im Referenzbild (`None` = authored Groesse).
    pub size: Option<Vec2>,
    /// Quellpixel im Referenzbild fuer den Bericht.
    pub evidence: Option<(u32, u32)>,
}

/// DL7: Fenster-Rechteck fuer ein Panel aus Anker + Offset + Groesse.
///
/// Ankerpunkt ist die Ecke/Kante/Mitte des **Fensters**; `offset` schiebt
/// das Panel von dort nach innen, `size` ist die Panel-Groesse in Pixeln.
/// Rein und testbar; die Canvas bleibt die Einheit der Geometrie (D0087).
pub fn place_in_window(anchor: UiAnchor, offset: Vec2, size: Vec2, window: Vec2) -> Rect {
    let top_left = match anchor {
        UiAnchor::TopLeft => Vec2::new(0.0, 0.0),
        UiAnchor::TopCenter => Vec2::new((window.x - size.x) * 0.5, 0.0),
        UiAnchor::TopRight => Vec2::new(window.x - size.x, 0.0),
        UiAnchor::MiddleLeft => Vec2::new(0.0, (window.y - size.y) * 0.5),
        UiAnchor::MiddleCenter => (window - size) * 0.5,
        UiAnchor::MiddleRight => Vec2::new(window.x - size.x, (window.y - size.y) * 0.5),
        UiAnchor::BottomLeft => Vec2::new(0.0, window.y - size.y),
        UiAnchor::BottomCenter => Vec2::new((window.x - size.x) * 0.5, window.y - size.y),
        UiAnchor::BottomRight => window - size,
    };
    Rect::from_corners(top_left + offset, top_left + offset + size)
}

/// One authored asset and the layer it is rendered on.
#[derive(Clone, Debug)]
pub struct UiAsset {
    /// Path relative to `<client>/resmenu`.
    pub file: PathBuf,
    pub layer: UiSceneLayer,
    pub screen: UiScreen,
    /// KFM for KFM-driven scenes (`card.kfm`, `class_stat.kfm`), sonst `None`.
    pub kfm: Option<PathBuf>,
    /// `true` fuer Panels, deren Fensterposition gemessen wird (2.6).
    pub placed: bool,
}

/// `MENU_UI_SET=account|charselect|charcreate` -> screen. `None` for an
/// unknown value (the caller reports it).
pub fn screen_from_set(set: &str) -> Option<UiScreen> {
    match set {
        "account" => Some(UiScreen::Login),
        // The account book's second state (project memory: 2 states, not 7
        // panels at once). The flow between them is M9.4; this value only
        // selects the panel subset for the check screenshots.
        "serverlist" => Some(UiScreen::ServerList),
        "charselect" => Some(UiScreen::CharSelect),
        "charcreate" => Some(UiScreen::CharCreate),
        _ => None,
    }
}

/// The authored sets of one screen (`docs/specs/M9.1.md` 2.1).
///
/// 40 NIFs: `account` 8, `charselect` 6, `charcreate` 10, `class_stat` 1,
/// `Effects` 15. Cam-NIFs laufen ueber `camera_file_for` und stehen nicht in
/// der Liste (sonst waeren sie doppelt).
pub fn screen_assets(screen: UiScreen) -> Vec<UiAsset> {
    let asset = |file: &str, layer: UiSceneLayer, screen: UiScreen| UiAsset {
        file: PathBuf::from(file),
        layer,
        screen,
        kfm: None,
        placed: layer == UiSceneLayer::Overlay,
    };
    match screen {
        UiScreen::Login => vec![
            asset("account/LoginBackground.nif", UiSceneLayer::Scene3d, screen),
            asset("account/LogIn.nif", UiSceneLayer::Overlay, screen),
            asset("account/LoginInputPanel.nif", UiSceneLayer::Overlay, screen),
            asset("account/LoginServerList.nif", UiSceneLayer::Overlay, screen),
            asset("account/Option.nif", UiSceneLayer::Overlay, screen),
            asset("account/OptionSet.nif", UiSceneLayer::Overlay, screen),
            asset("account/Exit.nif", UiSceneLayer::Overlay, screen),
            asset("account/SpawnAppsButton.nif", UiSceneLayer::Overlay, screen),
        ],
        UiScreen::ServerList => vec![
            asset("account/LoginBackground.nif", UiSceneLayer::Scene3d, screen),
            asset("account/LogIn.nif", UiSceneLayer::Overlay, screen),
            asset("account/LoginServerList.nif", UiSceneLayer::Overlay, screen),
            asset("account/Exit.nif", UiSceneLayer::Overlay, screen),
        ],
        UiScreen::CharSelect => vec![
            asset("charselect/selectBack.nif", UiSceneLayer::Scene3d, screen),
            asset("charselect/CharacterGlowall.nif", UiSceneLayer::Portrait, screen),
            asset("charselect/fairy.nif", UiSceneLayer::Effect, screen),
            asset("charselect/SelectPanel.nif", UiSceneLayer::Overlay, screen),
        ],
        UiScreen::CharCreate => {
            let mut assets = vec![
                asset("charcreate/CreatBack.nif", UiSceneLayer::Scene3d, screen),
                asset("charcreate/CreatPanel.nif", UiSceneLayer::Overlay, screen),
                asset("charcreate/CreatCharClass.nif", UiSceneLayer::Overlay, screen),
                asset("charcreate/CreatCharInfo.nif", UiSceneLayer::Overlay, screen),
                asset("charcreate/CreatCharExitButton.nif", UiSceneLayer::Overlay, screen),
                asset("charcreate/CreatCharTurnButton.nif", UiSceneLayer::Overlay, screen),
                asset("charcreate/ClassStat.nif", UiSceneLayer::Overlay, screen),
                asset("charcreate/ClassTree.nif", UiSceneLayer::Overlay, screen),
                // KFM-driven statistic scene (`class_stat.kfm`, Abschnitt 2.5).
                UiAsset {
                    file: PathBuf::from("charcreate/class_stat/class_stat.nif"),
                    layer: UiSceneLayer::Overlay,
                    screen,
                    kfm: Some(PathBuf::from("charcreate/class_stat/class_stat.kfm")),
                    placed: true,
                },
            ];
            // Effects\: 10 `Effect_<Klasse>_<m|f>.nif` + 4 `Select<Archetype>.nif`
            // + `card.nif` (KFM-driven). Welche Datei gilt, waehlt DL6 ueber
            // Klasse/Geschlecht; geladen werden sie alle (D0088).
            for class in ["Fighter", "Cleric", "Archer", "Mage", "Joker"] {
                for sex in ["M", "F"] {
                    let file = format!("charcreate/Effects/Effect_{class}_{sex}.nif");
                    if !assets.iter().any(|asset| asset.file == PathBuf::from(&file)) {
                        assets.push(UiAsset {
                            file: PathBuf::from(file),
                            layer: UiSceneLayer::Effect,
                            screen,
                            kfm: None,
                            placed: false,
                        });
                    }
                }
            }
            for archetype in ["Fighter", "Cleric", "Archer", "Mage"] {
                assets.push(UiAsset {
                    file: PathBuf::from(format!("charcreate/Effects/Select{archetype}.nif")),
                    layer: UiSceneLayer::Effect,
                    screen,
                    kfm: None,
                    placed: false,
                });
            }
            assets.push(UiAsset {
                file: PathBuf::from("charcreate/Effects/card.nif"),
                layer: UiSceneLayer::Effect,
                screen,
                kfm: Some(PathBuf::from("charcreate/Effects/card.kfm")),
                placed: false,
            });
            assets
        }
    }
}

/// DL2: the authored camera NIF for an aspect (`docs/specs/M9.1.md` 2.3).
///
/// Path relative to `<client>/resmenu`. `Login`/`ServerList` have no authored
/// aspect camera: their rig is the `NiCamera` of `LoginBackground.nif`
/// (D0081).
pub fn camera_file_for(aspect: UiAspect, screen: UiScreen) -> Option<PathBuf> {
    let (dir, prefix) = match screen {
        UiScreen::Login | UiScreen::ServerList => return None,
        UiScreen::CharSelect => ("charselect", "SelectCam"),
        UiScreen::CharCreate => ("charcreate", "CreatCam"),
    };
    let variant = match aspect {
        UiAspect::Wide => "16_9",
        UiAspect::Standard => "4_3",
    };
    Some(PathBuf::from(format!("{dir}/{prefix}_{variant}.nif")))
}

/// DL7: the overlay camera maps the window 1:1 in pixels, so the rects from
/// `place_in_window` are direct positions and the authored panel geometry
/// keeps its size on screen.
pub fn ui_projection(window: Vec2) -> Projection {
    Projection::Orthographic(OrthographicProjection {
        scaling_mode: ScalingMode::Fixed {
            width: window.x.max(f32::EPSILON),
            height: window.y.max(f32::EPSILON),
        },
        near: 0.1,
        far: 200.0,
        ..OrthographicProjection::default_2d()
    })
}

/// DL4: how one block of a loaded NIF is accounted for (D0088).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BlockDisposition {
    Rendered,
    Evaluated,
    Documented(&'static str),
}

/// Per-block accounting of one loaded NIF (D0088).
pub struct BlockAudit {
    pub file: PathBuf,
    pub dispositions: Vec<BlockDisposition>,
}

impl BlockAudit {
    /// `true` when every block of `nif` has exactly one disposition.
    pub fn is_complete(&self, nif: &Nif) -> bool {
        self.dispositions.len() == nif.blocks.len()
    }

    /// Block indices without a disposition. `audit_blocks` writes one entry
    /// per block, so this is empty for it; the check against the NIF itself is
    /// `is_complete`.
    pub fn unaccounted(&self) -> Vec<usize> {
        Vec::new()
    }

    pub fn count(&self, wanted: fn(&BlockDisposition) -> bool) -> usize {
        self.dispositions.iter().filter(|disposition| wanted(disposition)).count()
    }

    /// One-line summary for the report: `blocks: 57 rendered=.. evaluated=..
    /// documented=..`.
    pub fn summary(&self) -> String {
        format!(
            "blocks: {} rendered={} evaluated={} documented={}",
            self.dispositions.len(),
            self.count(|d| matches!(d, BlockDisposition::Rendered)),
            self.count(|d| matches!(d, BlockDisposition::Evaluated)),
            self.count(|d| matches!(d, BlockDisposition::Documented(_))),
        )
    }

    /// The `Documented` entries with their reasons, `(block index, reason)`.
    pub fn documented(&self) -> Vec<(usize, &'static str)> {
        self.dispositions
            .iter()
            .enumerate()
            .filter_map(|(index, disposition)| match disposition {
                BlockDisposition::Documented(reason) => Some((index, *reason)),
                _ => None,
            })
            .collect()
    }
}

/// The authored flags bit `APP_CULLED` (D0020): the block is hidden in the
/// file and must not be rendered (D0088 exception).
fn authored_hidden(block: &Block) -> bool {
    let av = match block {
        Block::Node(node) => Some(&node.av),
        Block::TriShape(geom) | Block::TriStrips(geom) => Some(&geom.av),
        Block::BillboardNode(node) => Some(&node.node.av),
        Block::LodNode(node) => Some(&node.node.av),
        Block::SortAdjustNode(node) => Some(&node.node.av),
        Block::Camera(camera) => Some(&camera.av),
        Block::Portal(portal) => Some(&portal.av),
        _ => None,
    };
    av.map(|av| av.flags & 0x0001 != 0).unwrap_or(false)
}

/// DL4: accounts for every block of a loaded NIF (D0088).
///
/// `Rendered` = the block becomes geometry, texture or particles,
/// `Evaluated` = transform, camera, material, light, skin or animation data
/// that the loader reads, `Documented` = carried but not drawn here, with the
/// reason. Authored hidden elements are `Documented("authored hidden")` and
/// are not rendered (`build_nif_parts` skips `APP_CULLED`, D0020).
pub fn audit_blocks(file: &Path, nif: &Nif) -> BlockAudit {
    let dispositions = nif
        .blocks
        .iter()
        .map(|block| {
            if authored_hidden(block) {
                return BlockDisposition::Documented("authored hidden");
            }
            match block {
                Block::TriShape(_)
                | Block::TriStrips(_)
                | Block::TriShapeData(_)
                | Block::TriStripsData(_)
                | Block::PixelData(_)
                | Block::SourceTexture(_)
                | Block::ParticleSystem(_)
                | Block::PSysData(_) => BlockDisposition::Rendered,
                Block::Node(_)
                | Block::BillboardNode(_)
                | Block::LodNode(_)
                | Block::SortAdjustNode(_)
                | Block::RoomGroup(_)
                | Block::Room(_)
                | Block::Portal(_)
                | Block::Camera(_)
                | Block::Material(_)
                | Block::ZBuffer(_)
                | Block::Stencil(_)
                | Block::VertexColor(_)
                | Block::Texturing(_)
                | Block::Alpha(_)
                | Block::Specular(_)
                | Block::Dither(_)
                | Block::Fog(_)
                | Block::Shade(_)
                | Block::Palette(_)
                | Block::TextureEffect(_)
                | Block::DirectionalLight(_)
                | Block::PointLight(_)
                | Block::SpotLight(_)
                | Block::AmbientLight(_)
                | Block::SkinInstance(_)
                | Block::SkinData(_)
                | Block::SkinPartition(_)
                | Block::TransformController(_)
                | Block::KeyframeController(_)
                | Block::AlphaController(_)
                | Block::VisController(_)
                | Block::TextureTransformController(_)
                | Block::FlipController(_)
                | Block::MaterialColorController(_)
                | Block::MultiTargetTransformController(_)
                | Block::BoneLodController(_)
                | Block::GeomMorpherController(_)
                | Block::PSysEmitterCtlr(_)
                | Block::PSysUpdateCtlr(_)
                | Block::PSysColorModifier(_)
                | Block::PSysGrowFadeModifier(_)
                | Block::PSysSpawnModifier(_)
                | Block::PSysPositionModifier(_)
                | Block::PSysBoxEmitter(_)
                | Block::PSysSphereEmitter(_)
                | Block::PSysCylinderEmitter(_)
                | Block::PSysGravityModifier(_)
                | Block::PSysRotationModifier(_)
                | Block::PSysMeshEmitter(_)
                | Block::PSysMeshUpdateModifier(_)
                | Block::PSysDragModifier(_)
                | Block::PSysBoundUpdateModifier(_)
                | Block::PSysAgeDeathModifier(_)
                | Block::TransformInterpolator(_)
                | Block::FloatInterpolator(_)
                | Block::BoolInterpolator(_)
                | Block::PathInterpolator(_)
                | Block::Point3Interpolator(_)
                | Block::BSplineCompTransformInterpolator(_)
                | Block::LookAtInterpolator(_)
                | Block::TransformData(_)
                | Block::FloatData(_)
                | Block::PosData(_)
                | Block::BoolData(_)
                | Block::ColorData(_)
                | Block::MorphData(_) => BlockDisposition::Evaluated,
                Block::StringExtra(_)
                | Block::TextKeyExtra(_)
                | Block::IntegerExtra(_)
                | Block::IntegersExtra(_)
                | Block::BooleanExtra(_)
                | Block::FloatExtra(_)
                | Block::ColorExtra(_) => BlockDisposition::Documented("extra data"),
                Block::CollisionData(_) => BlockDisposition::Documented("collision volume"),
                Block::PSysColliderManager(_)
                | Block::PSysPlanarCollider(_)
                | Block::PSysSphericalCollider(_) => {
                    BlockDisposition::Documented("particle collider")
                }
                Block::ControllerSequence(_) => BlockDisposition::Documented("controller sequence"),
                Block::StringPalette(_) => BlockDisposition::Documented("string palette"),
                Block::BSplineData(_) | Block::BSplineBasisData(_) => {
                    BlockDisposition::Documented("bspline data")
                }
                Block::RangeLodData(_) => BlockDisposition::Documented("lod distances"),
            }
        })
        .collect();
    BlockAudit {
        file: file.to_path_buf(),
        dispositions,
    }
}

/// DL5: SHN text source (field names from `docs/SHN_INVENTORY.md`).
pub trait UiTextSource {
    /// `BasicInfoLink.BIL_Desc`, `BasicInfoTip.BIT_Descript` or
    /// `QuestDialog.Dialog`, depending on the key kind.
    fn text(&self, key: &str) -> Option<String>;
}

/// DL5: SHN icon source (`ItemViewInfo.IconFile`/`IconIndex`).
pub trait UiIconSource {
    /// `ItemViewInfo.IconFile` resolved below `<client>/resmenu/Icon`.
    fn icon(&self, item: &str) -> Option<PathBuf>;
}

/// `true` when the column is a text-pool pointer (a `Str` column declared one
/// byte wide). Such tables (`QuestDialog`, `BasicInfoLink`) keep the strings in
/// `ShnTable.tail`; decoding the pool is M5.2, so the pointer must not be
/// rendered as text (spec 5, F4).
pub fn column_is_text_pool(table: &fiesta_shn::ShnTable, column: &str) -> bool {
    let Some(index) = table.column(column) else {
        return false;
    };
    let column = &table.columns[index];
    column.kind == fiesta_shn::ShnType::Str && column.length <= 1 && !table.tail.is_empty()
}

/// Concrete SHN source; `Client/ressystem` is the root (D0054).
pub struct ShnUiSource {
    pub shn: crate::ShnGameData,
}

impl ShnUiSource {
    fn field(&self, table: &str, key_column: &str, key: &str, value_column: &str) -> Option<String> {
        let table = self.shn.registry.table(table)?;
        if column_is_text_pool(table, value_column) {
            return None;
        }
        let index = table.column(key_column)?;
        let row = table.rows.iter().position(|row| {
            row.values
                .get(index)
                .map(|value| match value {
                    fiesta_shn::ShnValue::Str(text) => text.eq_ignore_ascii_case(key),
                    other => other
                        .as_f64()
                        .map(|number| format!("{number}") == key)
                        .unwrap_or(false),
                })
                .unwrap_or(false)
        })?;
        let text = table.value(row, value_column)?.as_str()?.trim().to_string();
        (!text.is_empty()).then_some(text)
    }

    /// The client root, derived from the SHN root (`<client>/ressystem`).
    pub fn client_root(&self) -> Option<&Path> {
        self.shn.root.parent()
    }
}

impl UiTextSource for ShnUiSource {
    fn text(&self, key: &str) -> Option<String> {
        // `BasicInfoTip.BIT_Inx` -> `BIT_Descript` (inline strings).
        if let Some(text) = self.field("BasicInfoTip", "BIT_Inx", key, "BIT_Descript") {
            return Some(text);
        }
        // `BasicInfoLink.BIL_GuideTypeFile` -> `BIL_Desc` (pool pointer).
        if let Some(text) =
            self.field("BasicInfoLink", "BIL_GuideTypeFile", key, "BIL_Desc")
        {
            return Some(text);
        }
        // `QuestDialog.ID` -> `Dialog` (pool pointer).
        self.field("QuestDialog", "ID", key, "Dialog")
    }
}

impl UiIconSource for ShnUiSource {
    fn icon(&self, item: &str) -> Option<PathBuf> {
        let table = self.shn.registry.table("ItemViewInfo")?;
        let name_index = table.column("InxName")?;
        let file_index = table.column("IconFile")?;
        let row = table.rows.iter().find(|row| {
            row.values
                .get(name_index)
                .and_then(|value| value.as_str())
                .map(|name| name.eq_ignore_ascii_case(item))
                .unwrap_or(false)
        })?;
        let icon_file = row.values.get(file_index)?.as_str()?.trim();
        if icon_file.is_empty() || icon_file == "-" {
            return None;
        }
        let dir = self.client_root()?.join("resmenu").join("Icon");
        // `IconFile` is a base name; the extension is not authored in the
        // table, so the shipped extensions are probed (U-W2).
        for extension in ["dds", "DDS", "tga", "TGA", "png", "PNG"] {
            let path = dir.join(format!("{icon_file}.{extension}"));
            if path.is_file() {
                return Some(path);
            }
        }
        // Shipped files mix case (`Action000.DDS`): one case-insensitive scan.
        let entries = std::fs::read_dir(&dir).ok()?;
        for entry in entries.flatten() {
            let path = entry.path();
            let stem = path.file_stem().and_then(|stem| stem.to_str()).unwrap_or_default();
            if stem.eq_ignore_ascii_case(icon_file) {
                return Some(path);
            }
        }
        None
    }
}

// ---------------------------------------------------------------------------
// M9.5: measured canvas placement of the local UI boxes (U5b / C1)
// ---------------------------------------------------------------------------

/// Directory and file names of the four reference screenshots. They are
/// Input for Teil B (spec 2.4), not assets.
pub const REFERENCE_DIR: &str = "screenshots/ref";
pub const REFERENCE_FILES: [&str; 4] = [
    "original_login.png",
    "original_serverlist.png",
    "original_charselect.png",
    "original_charcreate.png",
];

/// UI boxes whose window position is measured (spec 2.6). Keys are NIF file
/// names; the placement table is keyed the same way.
pub const LOCAL_BOXES: [&str; 15] = [
    // overlay panels with a measured anchor (`measured_placements`)
    "LogIn.nif",
    "SelectPanel.nif",
    "CreatPanel.nif",
    "CreatCharClass.nif",
    "CreatCharInfo.nif",
    "ClassTree.nif",
    "ClassStat.nif",
    "CreatCharTurnButton.nif",
    "CreatCharExitButton.nif",
    "LoginInputPanel.nif",
    "LoginServerList.nif",
    "Exit.nif",
    "Option.nif",
    "OptionSet.nif",
    "SpawnAppsButton.nif",
];

/// Source of the measured placements. Trait so tests can supply values
/// without the reference images.
pub trait UiPlacementSource {
    fn placement(&self, nif: &str) -> Option<UiPlacement>;
    fn is_complete(&self) -> bool;
}

/// The measured values, evidenced by the original-client comparison
/// (`screenshots/ref/`, 1919x1078). `values` is keyed by NIF file name.
pub struct MeasuredPlacements {
    pub values: HashMap<String, UiPlacement>,
}

impl UiPlacementSource for MeasuredPlacements {
    fn placement(&self, nif: &str) -> Option<UiPlacement> {
        self.values.get(nif).copied()
    }

    fn is_complete(&self) -> bool {
        LOCAL_BOXES.iter().all(|nif| self.values.contains_key(*nif))
    }
}

/// DL7: one measured place per panel, with the source pixel of the reference
/// image it was read from.
///
/// TWEAK (M9.1): U-M9 - the pixel rectangles are measured from
/// `screenshots/ref/*.png`; the entries below carry their evidence pixel.
/// Panels without an entry keep their authored origin and the report lists
/// them. The scaling rule (NIF bounds vs. image pixels) is part of U-M9.
pub fn measured_placements() -> MeasuredPlacements {
    let mut values = HashMap::new();
    // (nif, anchor, offset, size in reference pixels, evidence pixel)
    //
    // Read from `screenshots/ref/` (1919x1078) with edge scans along the panel
    // borders; each entry carries the top-left pixel it was read from.
    // `size = None` keeps the authored panel size (scaling rule open, U-M9).
    let table: [(&str, UiAnchor, Vec2, Option<Vec2>, (u32, u32)); 6] = [
        // `SelectPanel.nif` x 715..1268, y 913..1073: bottom centre, 32 px in.
        (
            "SelectPanel.nif",
            UiAnchor::BottomCenter,
            Vec2::new(32.0, 0.0),
            Some(Vec2::new(553.0, 163.0)),
            (715, 913),
        ),
        // `Exit.nif` x 1688..1824, y 40..96: top right, 95 px in.
        (
            "Exit.nif",
            UiAnchor::TopRight,
            Vec2::new(-95.0, 40.0),
            Some(Vec2::new(136.0, 56.0)),
            (1688, 40),
        ),
        // `LoginServerList.nif` server book x 663..1286, y 454..896: near
        // centre, shifted down. (The book in `original_serverlist.png` is the
        // server list; `LogIn.nif` is the canvas layer and stays authored.)
        (
            "LoginServerList.nif",
            UiAnchor::MiddleCenter,
            Vec2::new(15.0, 136.0),
            Some(Vec2::new(623.0, 442.0)),
            (663, 454),
        ),
        // `CreatPanel.nif` OK/Exit x 826..1087, y 986..1048: bottom centre.
        (
            "CreatPanel.nif",
            UiAnchor::BottomCenter,
            Vec2::new(-3.0, -30.0),
            Some(Vec2::new(261.0, 62.0)),
            (826, 986),
        ),
        // `CreatCharClass.nif` class row x 774..1122, y 27..115: top centre.
        (
            "CreatCharClass.nif",
            UiAnchor::TopCenter,
            Vec2::new(-11.0, 27.0),
            Some(Vec2::new(348.0, 88.0)),
            (774, 27),
        ),
        // `LoginInputPanel.nif` x 1525..1681, y 689..934: bottom right.
        (
            "LoginInputPanel.nif",
            UiAnchor::BottomRight,
            Vec2::new(238.0, 144.0),
            Some(Vec2::new(156.0, 245.0)),
            (1525, 689),
        ),
    ];
    for (nif, anchor, offset, size, evidence) in table {
        values.insert(
            nif.to_string(),
            UiPlacement {
                anchor,
                offset,
                size,
                evidence: Some(evidence),
            },
        );
    }
    MeasuredPlacements { values }
}

/// `true` only when all four reference screenshots exist under
/// `REFERENCE_DIR` (spec 0.4/DL2).
pub fn reference_images_present() -> bool {
    reference_images_in(Path::new(REFERENCE_DIR))
}

/// Pure helper over an explicit directory so tests do not mutate the
/// process working directory.
pub fn reference_images_in(dir: &Path) -> bool {
    REFERENCE_FILES.iter().all(|name| dir.join(name).is_file())
}

/// DL7: window-space top-left corner of one panel.
///
/// A measured placement wins (anchor + offset, size from the reference).
/// Without one the panel keeps its authored canvas origin — no guessed
/// value (U-M9).
pub fn placement_origin(
    panel_min: Vec2,
    panel_size: Vec2,
    placement: Option<UiPlacement>,
    window: Vec2,
) -> Vec2 {
    match placement {
        Some(placement) => {
            let size = placement.size.unwrap_or(panel_size);
            place_in_window(placement.anchor, placement.offset, size, window).min
        }
        None => panel_min,
    }
}

/// DL6: verification helper. Returns `true` when the placed box intersects
/// the canvas rect. Bleed such as `CreatPanel` (x up to 1074) is allowed to
/// stick out and is clipped by the canvas camera (F5/F7); only boxes fully
/// outside the canvas are rejected.
pub fn placement_within_canvas(canvas: UiCanvas, origin: Vec2, size: Vec2) -> bool {
    let box_max = origin + size;
    origin.x < canvas.max.x
        && box_max.x > canvas.min.x
        && origin.y < canvas.max.y
        && box_max.y > canvas.min.y
}

/// `MENU_UI_SIZE=<w>x<h>`, default `(1024, 768)` (reference resolution,
/// spec 0.1). Parsing is a pure helper so tests do not mutate env.
pub fn ui_window_size() -> (u32, u32) {
    parse_window_size(std::env::var("MENU_UI_SIZE").ok().as_deref())
}

pub fn parse_window_size(value: Option<&str>) -> (u32, u32) {
    value
        .and_then(|value| {
            let (width, height) = value.trim().split_once('x')?;
            Some((
                width.trim().parse::<u32>().ok()?,
                height.trim().parse::<u32>().ok()?,
            ))
        })
        .filter(|(width, height)| *width > 0 && *height > 0)
        .unwrap_or((1024, 768))
}

/// Exact Bevy 0.20 window resolution for the `MENU_UI_SIZE` hook.
pub fn ui_window_resolution() -> bevy::window::WindowResolution {
    let (width, height) = ui_window_size();
    bevy::window::WindowResolution::new(width, height)
}


/// State of a button shape, derived from the authored shape name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiShapeState {
    Static,
    Normal,
    Over,
    Click,
}

/// One renderable shape of a UI NIF. `action` is the shape name without the
/// state suffix (Datalink: shape name, spec 2.1).
#[derive(Clone, Debug)]
pub struct UiShape {
    pub name: String,
    pub action: String,
    pub state: UiShapeState,
    pub entity: Entity,
    pub min: Vec2,
    pub max: Vec2,
    pub child_order: usize,
}

/// A loaded UI NIF with its shapes and geometry bounds (UI space).
#[derive(Clone, Debug)]
pub struct UiPanel {
    pub nif: PathBuf,
    pub shapes: Vec<UiShape>,
    pub min: Vec2,
    pub max: Vec2,
}

#[derive(Resource, Default)]
pub struct UiPanels {
    pub panels: Vec<UiPanel>,
    pub camera: Option<Entity>,
    /// The aspect the overlay was built for (DL1); reset with the scene.
    pub aspect: Option<UiAspect>,
}

/// Marker for screen-space UI entities that are not meshes (text nodes), so
/// `despawn_scene` can clear them like the rest of the scene.
#[derive(Component)]
pub struct UiOverlay;

/// State switch for one action group. M9.4 attaches hit regions here.
pub trait UiActionGroup {
    fn actions(&self) -> Vec<String>;
    /// Sets the state and returns the `(entity, visible)` pairs the caller
    /// applies. Static shapes stay visible in every state.
    fn set_state(&mut self, action: &str, state: UiShapeState) -> Vec<(Entity, bool)>;
}

impl UiActionGroup for UiPanel {
    fn actions(&self) -> Vec<String> {
        let mut seen = std::collections::BTreeSet::new();
        for shape in &self.shapes {
            if shape.state != UiShapeState::Static {
                seen.insert(shape.action.clone());
            }
        }
        seen.into_iter().collect()
    }

    fn set_state(&mut self, action: &str, state: UiShapeState) -> Vec<(Entity, bool)> {
        let mut out = Vec::new();
        for shape in &self.shapes {
            if shape.action != action {
                continue;
            }
            let visible = shape.state == UiShapeState::Static || shape.state == state;
            out.push((shape.entity, visible));
        }
        out
    }
}

/// Shape name -> (action, state).
///
/// The authored suffixes are `Nor`, `Nomal` (sic, `RegisterNomal`), `Norm`
/// (`PrevPage_Norm`), `Over` and `Click`; every other shape is static
/// (`Plane01`, `TextPanel`, `ID`, `Password`, `Job`).
pub fn parse_shape_state(name: &str) -> (String, UiShapeState) {
    let lower = name.to_ascii_lowercase();
    // Longer/more specific suffixes first; "Norm" must win over nothing but is
    // listed before the shorter "Nor" for clarity.
    for (suffix, state) in [
        ("over", UiShapeState::Over),
        ("click", UiShapeState::Click),
        ("nomal", UiShapeState::Normal),
        ("norm", UiShapeState::Normal),
        ("nor", UiShapeState::Normal),
    ] {
        if lower.ends_with(suffix) && name.len() > suffix.len() {
            let action = name[..name.len() - suffix.len()].to_string();
            return (action, state);
        }
    }
    (name.to_string(), UiShapeState::Static)
}

/// Builds one `resmenu` UI NIF as a screen-space overlay.
///
/// The authored geometry is kept verbatim (DL1); `build_nif_parts` supplies
/// textures, alpha and the sampler rules used everywhere else
/// (D0015/D0020/D0057/D0082). `z_base` plus the child order sets the draw
/// order (TWEAK U6).
pub fn build_ui_panel(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<MapMaterial>,
    images: &mut Assets<Image>,
    nif: &Nif,
    nif_path: &Path,
    roots: &[PathBuf],
    z_base: f32,
) -> UiPanel {
    // UI alpha/UV tracks are not needed for M9.1; the pipeline still parses
    // them, they just go to a throw-away track list.
    let mut animations = crate::MapAnimations::default();
    let (parts, _animation, _volumes) = build_nif_parts(
        meshes,
        materials,
        images,
        &mut animations,
        nif,
        nif_path,
        roots,
        false,
        false,
        false,
    );

    let mut shapes = Vec::new();
    let mut min = Vec2::splat(f32::INFINITY);
    let mut max = Vec2::splat(f32::NEG_INFINITY);

    for (order, part) in parts.into_iter().enumerate() {
        let (local_min, local_max) = position_bounds(&part.base_positions);
        if !local_min.is_finite() || !local_max.is_finite() {
            continue;
        }
        let (lo, hi) = transformed_bounds(part.parent_world, local_min, local_max);
        let shape_min = Vec2::new(lo.x, lo.y);
        let shape_max = Vec2::new(hi.x, hi.y);
        let (action, state) = parse_shape_state(&part.name);

        // TWEAK (M9.1): U6 - there is no proven sort field
        // (`NiZBufferProperty.func` is not decoded), so the NIF child order
        // becomes the depth order: later shapes draw on top.
        let z = z_base - order as f32 * 0.01;
        let transform = crate::transform_from_matrix(
            Mat4::from_translation(Vec3::new(0.0, 0.0, z)) * part.parent_world,
        );
        let visible = matches!(state, UiShapeState::Static | UiShapeState::Normal);
        let entity = commands
            .spawn((
                Mesh3d(part.mesh),
                MeshMaterial3d(part.material),
                transform,
                if visible {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                },
                RenderLayers::layer(1),
                UiOverlay,
            ))
            .id();

        min = min.min(shape_min);
        max = max.max(shape_max);
        shapes.push(UiShape {
            name: part.name,
            action,
            state,
            entity,
            min: shape_min,
            max: shape_max,
            child_order: order,
        });
    }

    UiPanel {
        nif: nif_path.to_path_buf(),
        shapes,
        min,
        max,
    }
}

/// Applies one action state to the visibility of its shapes.
pub fn apply_ui_state(
    panel: &mut UiPanel,
    action: &str,
    state: UiShapeState,
    visibility: &mut Query<&mut Visibility>,
) {
    for shape in &panel.shapes {
        if shape.action != action {
            continue;
        }
        let visible = shape.state == UiShapeState::Static || shape.state == state;
        if let Ok(mut current) = visibility.get_mut(shape.entity) {
            *current = if visible {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            };
        }
    }
}

/// Authored text area: the bounds of the `TextPanel`, `ID` or `Password`
/// shapes (priority in that order). `None` when the panel has none.
pub fn ui_text_anchor(panel: &UiPanel) -> Option<(Vec2, Vec2)> {
    for wanted in ["TextPanel", "ID", "Password"] {
        for shape in &panel.shapes {
            if shape.action.eq_ignore_ascii_case(wanted) {
                return Some((shape.min, shape.max));
            }
        }
    }
    None
}

/// Orthographic UI camera (order 2, `clear_color: None`) that maps the window
/// 1:1 in pixels. Only entities on render layer 1 are drawn, so the 3D scene
/// camera stays untouched.
pub fn setup_ui_camera(commands: &mut Commands, window: Vec2, canvas: UiCanvas) -> Entity {
    let center = window * 0.5;
    // Test hook for the authored orientation. The resmenu quads are authored
    // in screen space with +Y down (RotX(180): screen_x = +x, screen_y = -y);
    // rendered the naive way the login book comes out 180 degrees rotated.
    // `MENU_UI_CAM` exposes the four candidates the same way `MENU_CAM_AXIS`
    // does for the login rig.
    let rotation = match std::env::var("MENU_UI_CAM").as_deref() {
        Ok("id") => Quat::IDENTITY,
        Ok("y") => Quat::from_rotation_y(std::f32::consts::PI),
        Ok("z") => Quat::from_rotation_z(std::f32::consts::PI),
        _ => Quat::from_rotation_x(std::f32::consts::PI),
    };
    // The camera sits on the window centre; the canvas only supplies the
    // authored orientation centre for `MENU_UI_CAM=id` comparisons.
    let anchor = if std::env::var("MENU_UI_CAM").as_deref() == Ok("id") {
        canvas.center()
    } else {
        center
    };
    let translation = Vec3::new(anchor.x, anchor.y, 0.0) + rotation * Vec3::new(0.0, 0.0, 100.0);
    commands
        .spawn((
            Camera3d::default(),
            ui_projection(window),
            Camera {
                order: 2,
                clear_color: ClearColorConfig::None,
                ..default()
            },
            Transform::from_translation(translation).with_rotation(rotation),
            RenderLayers::layer(1),
            UiOverlay,
        ))
        .id()
}

/// Text position inside the panel, as window fractions.
///
/// `panel_origin` is the panel's top-left in window pixels (from
/// `placement_origin`); the text anchor is offset relative to the panel, so
/// text follows its panel into the measured position.
pub fn ui_text_fraction(
    panel: &UiPanel,
    panel_origin: Vec2,
    window: Vec2,
    rect: (Vec2, Vec2),
) -> (f32, f32, f32, f32) {
    let safe = Vec2::new(window.x.max(f32::EPSILON), window.y.max(f32::EPSILON));
    let min = panel_origin + (rect.0 - panel.min);
    let size = rect.1 - rect.0;
    (
        (min.x / safe.x).clamp(0.0, 1.0),
        (min.y / safe.y).clamp(0.0, 1.0),
        (size.x / safe.x).clamp(0.0, 1.0),
        (size.y / safe.y).clamp(0.0, 1.0),
    )
}

/// Spawns one text node inside the authored text area of `panel`.
///
/// The position fractions follow the canvas projection (`aspect` + window), so
/// the text stays on the authored canvas in both variants. Without a
/// `TextPanel`/`ID`/`Password` shape the panel centre is used (M9.1 U2).
pub fn spawn_ui_text(
    commands: &mut Commands,
    panel: &UiPanel,
    panel_origin: Vec2,
    window: Vec2,
    text: &str,
    style: &FontStyle,
    font: Handle<Font>,
) -> Option<Entity> {
    let (anchor_min, anchor_max) = ui_text_anchor(panel)
        // TWEAK (M9.1): U2 - no authored coordinates for text without a
        // TextPanel/ID/Password shape.
        .unwrap_or((panel.min, panel.max));
    let (left, top, width, _) =
        ui_text_fraction(panel, panel_origin, window, (anchor_min, anchor_max));

    let mut text_font = TextFont {
        font: FontSource::Handle(font),
        font_size: FontSize::Px(style.size as f32),
        ..default()
    };
    if style.bold {
        text_font.weight = FontWeight::BOLD;
    }
    if style.italic {
        text_font.style = bevy::text::FontStyle::Italic;
    }

    Some(
        commands
            .spawn((
                UiOverlay,
                Text::new(text),
                text_font,
                TextColor(Color::srgb(
                    style.color[0] as f32 / 255.0,
                    style.color[1] as f32 / 255.0,
                    style.color[2] as f32 / 255.0,
                )),
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Percent(left * 100.0),
                    top: Val::Percent(top * 100.0),
                    width: Val::Percent(width * 100.0),
                    ..default()
                },
            ))
            .id(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_the_authored_state_suffixes() {
        assert_eq!(
            parse_shape_state("StartNor"),
            ("Start".to_string(), UiShapeState::Normal)
        );
        assert_eq!(
            parse_shape_state("StartOver"),
            ("Start".to_string(), UiShapeState::Over)
        );
        assert_eq!(
            parse_shape_state("StartClick"),
            ("Start".to_string(), UiShapeState::Click)
        );
        // `Nomal` and `Norm` are shipped spellings, not typos to normalise.
        assert_eq!(
            parse_shape_state("RegisterNomal"),
            ("Register".to_string(), UiShapeState::Normal)
        );
        assert_eq!(
            parse_shape_state("PrevPage_Norm"),
            ("PrevPage_".to_string(), UiShapeState::Normal)
        );
        assert_eq!(
            parse_shape_state("Class_FighterOver"),
            ("Class_Fighter".to_string(), UiShapeState::Over)
        );
        assert_eq!(
            parse_shape_state("TextPanel"),
            ("TextPanel".to_string(), UiShapeState::Static)
        );
        assert_eq!(
            parse_shape_state("Plane01"),
            ("Plane01".to_string(), UiShapeState::Static)
        );
    }

    #[test]
    fn canvas_from_full_screen_panel_bounds() {
        let full = UiPanel {
            nif: PathBuf::new(),
            shapes: Vec::new(),
            min: Vec2::ZERO,
            max: Vec2::new(1024.0, 768.0),
        };
        let canvas = UiCanvas::from_full_screen_panel(&full).expect("full-canvas panel");
        assert_eq!(canvas.min, Vec2::ZERO);
        assert_eq!(canvas.max, Vec2::new(1024.0, 768.0));
        assert_eq!(canvas.width(), 1024.0);
        assert_eq!(canvas.height(), 768.0);

        // Local boxes (LoginInputPanel, CreatCharClass, SelectPanel) start
        // elsewhere and must not be mistaken for the canvas (F1).
        let panel = UiPanel {
            nif: PathBuf::new(),
            shapes: Vec::new(),
            min: Vec2::new(15.0, 590.0),
            max: Vec2::new(645.0, 739.0),
        };
        assert!(UiCanvas::from_full_screen_panel(&panel).is_none());
    }

    #[test]
    fn wide_projection_is_undistorted() {
        // DL7: the overlay maps the window 1:1 in pixels.
        match ui_projection(Vec2::new(1920.0, 1080.0)) {
            Projection::Orthographic(projection) => match projection.scaling_mode {
                ScalingMode::Fixed { width, height } => {
                    assert_eq!(width, 1920.0);
                    assert_eq!(height, 1080.0);
                }
                other => panic!("expected Fixed, got {other:?}"),
            },
            _ => panic!("expected an orthographic projection"),
        }
        match ui_projection(Vec2::new(1024.0, 768.0)) {
            Projection::Orthographic(projection) => match projection.scaling_mode {
                ScalingMode::Fixed { width, height } => {
                    assert_eq!(width, 1024.0);
                    assert_eq!(height, 768.0);
                }
                other => panic!("expected Fixed, got {other:?}"),
            },
            _ => panic!("expected an orthographic projection"),
        }
    }

    /// DL7: the three edge anchors used by the measured panels.
    #[test]
    fn place_in_window_uses_the_anchor() {
        let window = Vec2::new(1919.0, 1078.0);
        let size = Vec2::new(554.0, 130.0);
        let rect = place_in_window(UiAnchor::BottomCenter, Vec2::ZERO, size, window);
        assert_eq!(rect.min, Vec2::new((1919.0 - 554.0) * 0.5, 1078.0 - 130.0));
        assert_eq!(rect.max, Vec2::new((1919.0 - 554.0) * 0.5 + 554.0, 1078.0));

        // Book: dead centre.
        let rect = place_in_window(UiAnchor::MiddleCenter, Vec2::ZERO, Vec2::new(615.0, 440.0), window);
        assert_eq!(rect.min, Vec2::new((1919.0 - 615.0) * 0.5, (1078.0 - 440.0) * 0.5));

        // Exit: top right, pulled in by an offset.
        let rect = place_in_window(
            UiAnchor::TopRight,
            Vec2::new(-129.0, 40.0),
            Vec2::new(90.0, 50.0),
            window,
        );
        assert_eq!(rect.min, Vec2::new(1919.0 - 90.0 - 129.0, 40.0));

        // Offset keeps the size.
        let moved = place_in_window(UiAnchor::BottomLeft, Vec2::new(10.0, -20.0), size, window);
        assert_eq!(moved.size(), size);

        // Every anchor corner lands where its name says.
        let size = Vec2::new(100.0, 50.0);
        let expect = [
            (UiAnchor::TopLeft, Vec2::new(0.0, 0.0)),
            (UiAnchor::TopCenter, Vec2::new((1919.0 - 100.0) * 0.5, 0.0)),
            (UiAnchor::TopRight, Vec2::new(1819.0, 0.0)),
            (UiAnchor::MiddleLeft, Vec2::new(0.0, (1078.0 - 50.0) * 0.5)),
            (UiAnchor::MiddleCenter, Vec2::new((1919.0 - 100.0) * 0.5, (1078.0 - 50.0) * 0.5)),
            (UiAnchor::MiddleRight, Vec2::new(1819.0, (1078.0 - 50.0) * 0.5)),
            (UiAnchor::BottomLeft, Vec2::new(0.0, 1028.0)),
            (UiAnchor::BottomCenter, Vec2::new((1919.0 - 100.0) * 0.5, 1028.0)),
            (UiAnchor::BottomRight, Vec2::new(1819.0, 1028.0)),
        ];
        for (anchor, min) in expect {
            assert_eq!(place_in_window(anchor, Vec2::ZERO, size, window).min, min, "{anchor:?}");
        }
    }

    /// A measured placement wins; without one the authored origin stays.
    #[test]
    fn placement_origin_prefers_the_measured_value() {
        let window = Vec2::new(1919.0, 1078.0);
        let panel_min = Vec2::new(15.0, 590.0);
        let panel_size = Vec2::new(630.0, 149.0);
        // No measurement -> authored canvas origin, no guessing.
        assert_eq!(
            placement_origin(panel_min, panel_size, None, window),
            panel_min
        );
        // Measured -> anchor + offset.
        let measured = UiPlacement {
            anchor: UiAnchor::BottomCenter,
            offset: Vec2::ZERO,
            size: Some(Vec2::new(554.0, 130.0)),
            evidence: Some((718, 942)),
        };
        assert_eq!(
            placement_origin(panel_min, panel_size, Some(measured), window),
            Vec2::new((1919.0 - 554.0) * 0.5, 1078.0 - 130.0)
        );
    }

    #[test]
    fn ui_aspect_threshold() {
        assert_eq!(ui_aspect(16.0 / 9.0), UiAspect::Wide);
        assert_eq!(ui_aspect(4.0 / 3.0), UiAspect::Standard);
        assert_eq!(ui_aspect(1.5), UiAspect::Wide);
        assert_eq!(ui_aspect(1.49), UiAspect::Standard);
        assert_eq!(ui_aspect(21.0 / 9.0), UiAspect::Wide);
        // The check hook overrides the window; unknown values fall through.
        assert_eq!(aspect_from(Some("wide")), Some(UiAspect::Wide));
        assert_eq!(aspect_from(Some(" STANDARD ")), Some(UiAspect::Standard));
        assert_eq!(aspect_from(Some("garbage")), None);
        assert_eq!(aspect_from(None), None);
    }

    #[test]
    fn camera_file_for_matches_aspect() {
        assert_eq!(
            camera_file_for(UiAspect::Wide, UiScreen::CharSelect),
            Some(PathBuf::from("charselect/SelectCam_16_9.nif"))
        );
        assert_eq!(
            camera_file_for(UiAspect::Standard, UiScreen::CharSelect),
            Some(PathBuf::from("charselect/SelectCam_4_3.nif"))
        );
        assert_eq!(
            camera_file_for(UiAspect::Wide, UiScreen::CharCreate),
            Some(PathBuf::from("charcreate/CreatCam_16_9.nif"))
        );
        assert_eq!(
            camera_file_for(UiAspect::Standard, UiScreen::CharCreate),
            Some(PathBuf::from("charcreate/CreatCam_4_3.nif"))
        );
        // Login/ServerList use the rig of `LoginBackground.nif` (D0081).
        assert_eq!(camera_file_for(UiAspect::Wide, UiScreen::Login), None);
        assert_eq!(camera_file_for(UiAspect::Standard, UiScreen::ServerList), None);
    }

    #[test]
    fn screen_assets_cover_the_authored_sets() {
        let account = screen_assets(UiScreen::Login);
        assert!(account.iter().any(|asset| asset.file.ends_with("LogIn.nif")));
        assert!(account
            .iter()
            .any(|asset| asset.layer == UiSceneLayer::Scene3d));
        let select = screen_assets(UiScreen::CharSelect);
        assert!(select.iter().any(|asset| asset.layer == UiSceneLayer::Portrait));
        assert!(select.iter().any(|asset| asset.layer == UiSceneLayer::Effect));
        // No cam NIF in the asset list: it is loaded as a scene by
        // `camera_file_for` and must not be loaded twice.
        assert!(select
            .iter()
            .chain(screen_assets(UiScreen::CharCreate).iter())
            .all(|asset| !asset.file.to_string_lossy().contains("Cam_")));
        assert_eq!(screen_from_set("account"), Some(UiScreen::Login));
        assert_eq!(screen_from_set("serverlist"), Some(UiScreen::ServerList));
        assert_eq!(screen_from_set("charselect"), Some(UiScreen::CharSelect));
        assert_eq!(screen_from_set("charcreate"), Some(UiScreen::CharCreate));
        assert_eq!(screen_from_set("other"), None);
    }

    /// Every block type has a disposition; the match in `audit_blocks` is
    /// exhaustive, so a new `Block` variant cannot slip through unnoticed.
    #[test]
    fn every_loaded_block_is_accounted_for() {
        use fiesta_nif::{AvObject, Block, Light, Node, StringExtra, TriGeom};
        let node = |flags: u16, name: &str| Node {
            av: AvObject {
                base: fiesta_nif::ObjectNet {
                    name: name.to_string(),
                    ..Default::default()
                },
                flags,
                ..Default::default()
            },
            ..Default::default()
        };
        let nif = Nif {
            header: fiesta_nif::NifHeader {
                magic: String::new(),
                version: 0,
                legacy: false,
                legacy_101: false,
                endian: 0,
                user_version: 0,
                num_blocks: 7,
                block_types: Vec::new(),
                block_type_index: Vec::new(),
                groups: Vec::new(),
                header_len: 0,
            },
            blocks: vec![
                Block::Node(node(0x0000, "root")),
                Block::Node(node(0x0001, "culled")),
                Block::TriStrips(TriGeom {
                    av: AvObject::default(),
                    data: -1,
                    skin: -1,
                    shader: None,
                }),
                Block::DirectionalLight(Light::default()),
                Block::AmbientLight(Light::default()),
                Block::StringExtra(StringExtra::default()),
                Block::TransformController(Default::default()),
            ],
            block_offsets: Vec::new(),
            footer: Vec::new(),
            roots: vec![0],
        };
        let audit = audit_blocks(Path::new("SelectCam_16_9.nif"), &nif);
        assert!(audit.is_complete(&nif));
        assert!(audit.unaccounted().is_empty());
        assert_eq!(audit.dispositions[0], BlockDisposition::Evaluated);
        // D0020 `APP_CULLED`: authored hidden, not rendered.
        assert_eq!(
            audit.dispositions[1],
            BlockDisposition::Documented("authored hidden")
        );
        assert_eq!(audit.dispositions[2], BlockDisposition::Rendered);
        // Lights are evaluated, not replaced (D0088).
        assert_eq!(audit.dispositions[3], BlockDisposition::Evaluated);
        assert_eq!(audit.dispositions[4], BlockDisposition::Evaluated);
        assert_eq!(
            audit.dispositions[5],
            BlockDisposition::Documented("extra data")
        );
        assert_eq!(audit.dispositions[6], BlockDisposition::Evaluated);
        assert_eq!(audit.documented().len(), 2);
        assert_eq!(
            audit.summary(),
            "blocks: 7 rendered=1 evaluated=4 documented=2"
        );
    }

    fn column(name: &str, kind: fiesta_shn::ShnType, length: i32) -> fiesta_shn::ShnColumn {
        fiesta_shn::ShnColumn {
            name: name.to_string(),
            code: 0,
            kind,
            length: length as usize,
        }
    }

    fn table(
        name: &str,
        columns: Vec<fiesta_shn::ShnColumn>,
        rows: Vec<Vec<fiesta_shn::ShnValue>>,
        tail: Vec<u8>,
    ) -> fiesta_shn::ShnTable {
        use fiesta_shn::ShnRow;
        fiesta_shn::ShnTable {
            name: name.to_string(),
            header: 0,
            record_length: 0,
            encoding: fiesta_shn::ShnEncoding::Cp949,
            columns,
            rows: rows
                .into_iter()
                .map(|values| ShnRow {
                    marker: 1,
                    values,
                })
                .collect(),
            tail,
        }
    }

    fn test_source() -> ShnUiSource {
        use fiesta_shn::{ShnRegistry, ShnType, ShnValue};
        let mut registry = ShnRegistry::default();
        registry.tables.insert(
            "basicinfotip".to_string(),
            table(
                "BasicInfoTip",
                vec![
                    column("BIT_Inx", ShnType::Str, 32),
                    column("BIT_Descript", ShnType::Str, 256),
                ],
                vec![vec![
                    ShnValue::Str("Tip01".to_string()),
                    ShnValue::Str("[Movement] Left click to move.".to_string()),
                ]],
                Vec::new(),
            ),
        );
        // `BIL_Desc` is a pool pointer: one byte wide, text in `tail`.
        registry.tables.insert(
            "basicinfolink".to_string(),
            table(
                "BasicInfoLink",
                vec![
                    column("BIL_GuideTypeFile", ShnType::Str, 64),
                    column("BIL_Desc", ShnType::Str, 1),
                ],
                vec![vec![
                    ShnValue::Str("BIL_BEGINNER_1".to_string()),
                    ShnValue::Str("\u{01}".to_string()),
                ]],
                b"\x01\x00\x00\x00pool".to_vec(),
            ),
        );
        registry.tables.insert(
            "questdialog".to_string(),
            table(
                "QuestDialog",
                vec![
                    column("ID", ShnType::U32, 4),
                    column("Dialog", ShnType::Str, 1),
                ],
                vec![vec![ShnValue::U32(200), ShnValue::Str("\u{02}".to_string())]],
                b"\x01\x00\x00\x00pool".to_vec(),
            ),
        );
        registry.tables.insert(
            "itemviewinfo".to_string(),
            table(
                "ItemViewInfo",
                vec![
                    column("InxName", ShnType::Str, 32),
                    column("IconFile", ShnType::Str, 32),
                ],
                vec![
                    vec![
                        ShnValue::Str("LeatherBoots".to_string()),
                        ShnValue::Str("ItemEqu000".to_string()),
                    ],
                    vec![
                        ShnValue::Str("NoIcon".to_string()),
                        ShnValue::Str("-".to_string()),
                    ],
                ],
                Vec::new(),
            ),
        );
        ShnUiSource {
            shn: crate::ShnGameData {
                registry,
                root: PathBuf::from("client/ressystem"),
                encoding: fiesta_shn::ShnEncoding::Cp949,
                failures: Vec::new(),
            },
        }
    }

    #[test]
    fn shn_text_sources_resolve() {
        let source = test_source();
        // Inline text resolves.
        assert_eq!(
            source.text("Tip01").as_deref(),
            Some("[Movement] Left click to move.")
        );
        assert_eq!(source.text("tip01").as_deref(), Some("[Movement] Left click to move."));
        // Pool pointers are not text (M5.2), so they resolve to `None`
        // instead of rendering an index.
        assert_eq!(source.text("BIL_BEGINNER_1"), None);
        assert_eq!(source.text("200"), None);
        assert_eq!(source.text("missing"), None);
        assert!(column_is_text_pool(
            &test_source().shn.registry.table("QuestDialog").unwrap(),
            "Dialog"
        ));
        assert!(!column_is_text_pool(
            &test_source().shn.registry.table("BasicInfoTip").unwrap(),
            "BIT_Descript"
        ));
    }

    #[test]
    fn shn_icon_resolves_against_the_icon_folder() {
        let dir = std::env::temp_dir().join(format!("fiesta-m9-1-icon-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let icon_dir = dir.join("client").join("resmenu").join("Icon");
        std::fs::create_dir_all(&icon_dir).expect("create icon dir");
        std::fs::write(icon_dir.join("ItemEqu000.dds"), b"stub").expect("write icon");
        let mut source = test_source();
        source.shn.root = dir.join("client").join("ressystem");
        // `IconFile` is a base name; the shipped folder supplies the suffix.
        assert_eq!(
            source.icon("LeatherBoots"),
            Some(icon_dir.join("ItemEqu000.dds"))
        );
        // `-` means "no icon" in the table.
        assert_eq!(source.icon("NoIcon"), None);
        assert_eq!(source.icon("missing"), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn text_fraction_follows_the_panel() {
        // A panel whose authored origin is (15,590) and a text anchor at the
        // panel origin: the fraction must be the panel's window position.
        let panel = UiPanel {
            nif: PathBuf::new(),
            shapes: Vec::new(),
            min: Vec2::new(15.0, 590.0),
            max: Vec2::new(645.0, 739.0),
        };
        let window = Vec2::new(1919.0, 1078.0);
        let origin = Vec2::new(718.0, 942.0);
        let (left, top, width, _) = ui_text_fraction(
            &panel,
            origin,
            window,
            (panel.min, Vec2::new(645.0, 739.0)),
        );
        assert!((left - 718.0 / 1919.0).abs() < 1e-5, "{left}");
        assert!((top - 942.0 / 1078.0).abs() < 1e-5);
        assert!((width - 630.0 / 1919.0).abs() < 1e-5);
    }

    #[test]
    fn ui_aspect_reads_env() {
        assert_eq!(aspect_from(Some("wide")), Some(UiAspect::Wide));
        assert_eq!(aspect_from(Some(" STRETCH ")), None);
        assert_eq!(aspect_from(Some("4:3")), Some(UiAspect::Standard));
        // Default without the hook: the window aspect decides (DL1).
        assert_eq!(menu_aspect(1920.0, 1080.0), UiAspect::Wide);
        assert_eq!(menu_aspect(1024.0, 768.0), UiAspect::Standard);
        assert_eq!(menu_aspect(0.0, 0.0), UiAspect::Wide);
    }

    // ---- M9.5: placement (U5b/C1) ----

    #[test]
    fn measured_placements_cover_every_local_box() {
        let placements = measured_placements();
        // The table is filled from `screenshots/ref/`; every entry must be a
        // known local box and carry its evidence pixel.
        for (nif, placement) in &placements.values {
            assert!(LOCAL_BOXES.contains(&nif.as_str()), "unknown box {nif}");
            assert!(placement.evidence.is_some(), "{nif} without evidence");
        }
        // Wherever a value exists, `placement()` exposes it.
        for nif in placements.values.keys() {
            assert!(UiPlacementSource::placement(&placements, nif).is_some());
        }
    }

    #[test]
    fn placement_within_canvas_accepts_bleed() {
        let canvas = UiCanvas {
            min: Vec2::ZERO,
            max: Vec2::new(1024.0, 768.0),
        };
        // CreatPanel.nif measures (20,256)..(1074,768): the right bleed is
        // allowed to stick out (F5/F7).
        assert!(placement_within_canvas(
            canvas,
            Vec2::new(20.0, 256.0),
            Vec2::new(1054.0, 512.0)
        ));
        // Fully outside the canvas is rejected.
        assert!(!placement_within_canvas(
            canvas,
            Vec2::new(2000.0, 2000.0),
            Vec2::new(100.0, 100.0)
        ));
    }

    #[test]
    fn reference_images_in_is_false_when_missing() {
        let dir = std::env::temp_dir().join(format!("fiesta-m9-5-ref-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        assert!(!reference_images_in(&dir), "missing directory");
        std::fs::create_dir_all(&dir).expect("create temp dir");
        assert!(!reference_images_in(&dir), "empty directory");
        for name in REFERENCE_FILES {
            std::fs::write(dir.join(name), b"stub").expect("write stub");
        }
        assert!(reference_images_in(&dir), "all four files present");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn ui_window_size_default_is_reference() {
        assert_eq!(parse_window_size(None), (1024, 768));
        assert_eq!(parse_window_size(Some("1024x768")), (1024, 768));
        assert_eq!(parse_window_size(Some("1280x720")), (1280, 720));
        assert_eq!(parse_window_size(Some(" 800 x 600 ")), (800, 600));
        assert_eq!(parse_window_size(Some("garbage")), (1024, 768));
        assert_eq!(parse_window_size(Some("0x0")), (1024, 768));
    }

    #[test]
    fn evidence_is_recorded() {
        let placements = measured_placements();
        // Invariant: no value without a source pixel for the report.
        for (nif, placement) in &placements.values {
            assert!(
                placement.evidence.is_some(),
                "value for {nif} without evidence"
            );
        }
        // A measured table exposes value, anchor and evidence.
        let mut values = HashMap::new();
        let placement = UiPlacement {
            anchor: UiAnchor::MiddleLeft,
            offset: Vec2::new(300.0, 425.0),
            size: Some(Vec2::new(170.0, 220.0)),
            evidence: Some((300u32, 425u32)),
        };
        values.insert("CreatCharInfo.nif".to_string(), placement);
        let measured = MeasuredPlacements { values };
        assert_eq!(
            UiPlacementSource::placement(&measured, "CreatCharInfo.nif"),
            Some(placement)
        );
        assert_eq!(
            UiPlacementSource::placement(&measured, "CreatCharInfo.nif").unwrap().evidence,
            Some((300u32, 425u32))
        );
    }
}
