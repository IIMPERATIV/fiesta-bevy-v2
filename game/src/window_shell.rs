//! Global window shell and typed display settings (GAME-012).
//!
//! The options UI consumes this API instead of writing `Window` fields. All
//! mode and resolution changes are queued and applied one action per frame, so
//! the same-frame mode/resolution crash recorded in GAME-002 cannot happen.
//! `FIESTA_RESOLUTION=WxH` is a developer hook used by the fixed-window check.

use std::collections::{BTreeSet, VecDeque};
use std::fmt;

use bevy::input::ButtonInput;
use bevy::prelude::*;
use bevy::window::{
    Monitor, MonitorSelection, OnMonitor, PrimaryWindow, VideoMode, VideoModeSelection, WindowMode,
    WindowPosition,
};

/// Adds the window-shell systems to the interactive app.
pub(crate) struct WindowShellPlugin;

impl Plugin for WindowShellPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<DisplaySettings>()
            .add_systems(Update, toggle_fullscreen)
            .add_systems(PostUpdate, drive_display_settings);
    }
}

/// A logical window resolution. The monitor list is converted from physical
/// video modes with the monitor scale factor, so the numbers match
/// `Window::width()` and `Window::height()`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DisplayResolution {
    pub width: u32,
    pub height: u32,
}

impl DisplayResolution {
    pub const fn new(width: u32, height: u32) -> Self {
        Self { width, height }
    }

    /// Current windowed logical size, rounded to whole pixels.
    pub fn from_window(window: &Window) -> Self {
        Self {
            width: window.resolution.width().round().max(1.0) as u32,
            height: window.resolution.height().round().max(1.0) as u32,
        }
    }

    pub const fn is_valid(self) -> bool {
        self.width > 0 && self.height > 0
    }
}

impl fmt::Display for DisplayResolution {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}x{}", self.width, self.height)
    }
}

/// The two modes this API owns. Exclusive fullscreen belongs to GAME-002's
/// leave rule and is treated as borderless for the user-facing state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DisplayMode {
    #[default]
    Windowed,
    BorderlessFullscreen,
}

impl DisplayMode {
    fn from_window_mode(mode: WindowMode) -> Self {
        if mode == WindowMode::Windowed {
            Self::Windowed
        } else {
            Self::BorderlessFullscreen
        }
    }

    pub const fn is_fullscreen(self) -> bool {
        matches!(self, Self::BorderlessFullscreen)
    }
}

/// Where the available resolution list came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResolutionSource {
    MonitorVideoModes,
    NativeOnlyFallback,
    MonitorMissing,
}

/// Typed display failure. The UI can show the message or keep the previous
/// mode; the API never changes to a guessed resolution.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DisplayError {
    WindowMissing,
    MonitorMissing,
    InvalidResolution {
        requested: DisplayResolution,
    },
    UnavailableResolution {
        requested: DisplayResolution,
        available: Vec<DisplayResolution>,
    },
}

impl fmt::Display for DisplayError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::WindowMissing => write!(f, "the primary window is not available"),
            Self::MonitorMissing => {
                write!(f, "the window has no monitor or the monitor reports no resolutions")
            }
            Self::InvalidResolution { requested } => write!(
                f,
                "invalid resolution {requested}; width and height must be positive"
            ),
            Self::UnavailableResolution {
                requested,
                available,
            } => {
                write!(
                    f,
                    "resolution {requested} is not offered by the current monitor; available:"
                )?;
                for resolution in available {
                    write!(f, " {resolution}")?;
                }
                Ok(())
            }
        }
    }
}

impl std::error::Error for DisplayError {}

/// The windowed size and position to restore after leaving fullscreen.
#[derive(Clone, Copy, Debug, PartialEq)]
struct WindowedPlacement {
    resolution: DisplayResolution,
    position: WindowPosition,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DisplayAction {
    SetResolution(DisplayResolution),
    EnterFullscreen,
    LeaveFullscreen,
    RestoreWindowed,
}

/// The display-settings resource read and requested by the options UI.
#[derive(Resource, Debug)]
pub struct DisplaySettings {
    mode: DisplayMode,
    resolution: DisplayResolution,
    available: Vec<DisplayResolution>,
    source: ResolutionSource,
    monitor: Option<Entity>,
    saved: Option<WindowedPlacement>,
    restore: Option<WindowedPlacement>,
    pending: VecDeque<DisplayAction>,
    error: Option<DisplayError>,
}

impl Default for DisplaySettings {
    fn default() -> Self {
        Self {
            mode: DisplayMode::Windowed,
            resolution: DisplayResolution::default(),
            available: Vec::new(),
            source: ResolutionSource::MonitorMissing,
            monitor: None,
            saved: None,
            restore: None,
            pending: VecDeque::new(),
            error: None,
        }
    }
}

#[allow(dead_code)] // Read by UI-012; kept as the typed display API.
impl DisplaySettings {
    /// Current windowed logical resolution. While fullscreen, this is the
    /// resolution that will be restored on exit.
    pub fn current_resolution(&self) -> DisplayResolution {
        self.resolution
    }

    pub fn mode(&self) -> DisplayMode {
        self.mode
    }

    pub fn is_fullscreen(&self) -> bool {
        self.mode.is_fullscreen()
    }

    pub fn available_resolutions(&self) -> &[DisplayResolution] {
        &self.available
    }

    pub fn resolution_source(&self) -> ResolutionSource {
        self.source
    }

    pub fn monitor(&self) -> Option<Entity> {
        self.monitor
    }

    pub fn last_error(&self) -> Option<&DisplayError> {
        self.error.as_ref()
    }

    pub fn clear_error(&mut self) {
        self.error = None;
    }

    /// Requests a resolution. The request is validated against the current
    /// monitor's list and applied in `PostUpdate`; in fullscreen it switches to
    /// the matching exclusive video mode so DSR modes can be selected. The
    /// options UI never writes `Window::resolution` itself.
    pub fn apply_resolution(
        &mut self,
        resolution: DisplayResolution,
    ) -> Result<(), DisplayError> {
        let resolution = validate_resolution(resolution, &self.available)?;
        self.pending.push_back(DisplayAction::SetResolution(resolution));
        self.error = None;
        Ok(())
    }

    /// Requests windowed or borderless fullscreen. The pure F11 decision in
    /// `plan_fullscreen_transition` is the only path.
    pub fn set_fullscreen(&mut self, on: bool) {
        let Some(action) = plan_fullscreen_transition(self.mode, on) else {
            return;
        };
        self.mode = if on {
            DisplayMode::BorderlessFullscreen
        } else {
            DisplayMode::Windowed
        };
        self.pending.push_back(action);
        self.error = None;
    }

    pub fn toggle_fullscreen(&mut self) {
        self.set_fullscreen(!self.is_fullscreen());
    }
}

/// Pure F11/options decision: one action per real state change.
fn plan_fullscreen_transition(mode: DisplayMode, on: bool) -> Option<DisplayAction> {
    match (mode, on) {
        (DisplayMode::Windowed, true) => Some(DisplayAction::EnterFullscreen),
        (DisplayMode::BorderlessFullscreen, false) => Some(DisplayAction::LeaveFullscreen),
        _ => None,
    }
}

/// Reuses the GAME-002 mode decision. Any non-windowed mode leaves fullscreen,
/// so an exclusive fullscreen path still has a way out.
fn plan_toggle(mode: WindowMode) -> WindowMode {
    if mode == WindowMode::Windowed {
        WindowMode::BorderlessFullscreen(MonitorSelection::Current)
    } else {
        WindowMode::Windowed
    }
}

/// Validates a requested resolution against the current monitor's list.
fn validate_resolution(
    requested: DisplayResolution,
    available: &[DisplayResolution],
) -> Result<DisplayResolution, DisplayError> {
    if !requested.is_valid() {
        return Err(DisplayError::InvalidResolution { requested });
    }
    if available.is_empty() {
        return Err(DisplayError::MonitorMissing);
    }
    if available.contains(&requested) {
        Ok(requested)
    } else {
        Err(DisplayError::UnavailableResolution {
            requested,
            available: available.to_vec(),
        })
    }
}

/// Deduped, sorted monitor resolutions in logical pixels. Refresh-rate
/// variants of the same size collapse; the native size is always present.
fn logical_resolution(monitor: &Monitor, physical: UVec2) -> DisplayResolution {
    let scale = if monitor.scale_factor > 0.0 {
        monitor.scale_factor as f32
    } else {
        1.0
    };
    DisplayResolution {
        width: (physical.x as f32 / scale).round().max(1.0) as u32,
        height: (physical.y as f32 / scale).round().max(1.0) as u32,
    }
}

fn monitor_resolutions(monitor: &Monitor) -> (Vec<DisplayResolution>, ResolutionSource) {
    let mut set = BTreeSet::new();
    for mode in &monitor.video_modes {
        let resolution = logical_resolution(monitor, mode.physical_size);
        if resolution.is_valid() {
            set.insert(resolution);
        }
    }
    let native = logical_resolution(monitor, monitor.physical_size());
    if native.is_valid() {
        set.insert(native);
    }
    if set.is_empty() {
        return (Vec::new(), ResolutionSource::MonitorMissing);
    }
    let source = if monitor.video_modes.is_empty() {
        ResolutionSource::NativeOnlyFallback
    } else {
        ResolutionSource::MonitorVideoModes
    };
    let mut list: Vec<_> = set.into_iter().collect();
    sort_resolutions(&mut list);
    (list, source)
}

/// The monitor video mode matching a logical resolution. DSR modes are
/// exposed as ordinary video modes by the driver.
fn video_mode_for(monitor: &Monitor, resolution: DisplayResolution) -> Option<VideoMode> {
    monitor
        .video_modes
        .iter()
        .find(|mode| logical_resolution(monitor, mode.physical_size) == resolution)
        .cloned()
}

fn sort_resolutions(list: &mut [DisplayResolution]) {
    list.sort_by(|a, b| {
        b.width
            .cmp(&a.width)
            .then_with(|| b.height.cmp(&a.height))
    });
}

fn parse_resolution(value: &str) -> Option<DisplayResolution> {
    let (width, height) = value
        .split_once('x')
        .or_else(|| value.split_once('X'))?;
    Some(DisplayResolution::new(
        width.trim().parse().ok()?,
        height.trim().parse().ok()?,
    ))
}

fn trace_enabled() -> bool {
    std::env::var_os("FIESTA_DISPLAY_TRACE").is_some()
}

/// F11 goes through the same typed path as the options UI.
fn toggle_fullscreen(
    keys: Res<ButtonInput<KeyCode>>,
    mut display: ResMut<DisplaySettings>,
) {
    if keys.just_pressed(KeyCode::F11) {
        display.toggle_fullscreen();
    }
}

/// Synchronizes the monitor list and applies one queued action per frame.
fn drive_display_settings(
    mut display: ResMut<DisplaySettings>,
    monitors: Query<&Monitor>,
    mut windows: Query<(&mut Window, Option<&OnMonitor>), With<PrimaryWindow>>,
    mut resolution_test_done: Local<bool>,
) {
    let Ok((mut window, on_monitor)) = windows.single_mut() else {
        display.error = Some(DisplayError::WindowMissing);
        return;
    };
    let window_mode = DisplayMode::from_window_mode(window.mode);
    if display.pending.is_empty() && window_mode != display.mode {
        display.mode = window_mode;
    }
    if !display.is_fullscreen() {
        display.resolution = DisplayResolution::from_window(&window);
    }

    if let Some(on_monitor) = on_monitor {
        if let Ok(monitor) = monitors.get(on_monitor.0) {
            let (mut list, source) = monitor_resolutions(monitor);
            if display.resolution.is_valid() && !list.contains(&display.resolution) {
                list.push(display.resolution);
                sort_resolutions(&mut list);
            }
            if display.available != list
                || display.source != source
                || display.monitor != Some(on_monitor.0)
            {
                if trace_enabled() {
                    println!(
                        "display: monitor {:?} source {:?} resolutions {:?}",
                        monitor.name, source, list
                    );
                }
                display.available = list;
                display.source = source;
                display.monitor = Some(on_monitor.0);
            }
        } else {
            display.available.clear();
            display.source = ResolutionSource::MonitorMissing;
            display.monitor = None;
        }
    } else {
        display.available.clear();
        display.source = ResolutionSource::MonitorMissing;
        display.monitor = None;
    }

    if !*resolution_test_done {
        match std::env::var("FIESTA_RESOLUTION") {
            Ok(value) => {
                if !display.available.is_empty() {
                    *resolution_test_done = true;
                    match parse_resolution(&value) {
                        Some(resolution) => {
                            if let Err(error) = display.apply_resolution(resolution) {
                                eprintln!("display: FIESTA_RESOLUTION: {error}");
                            }
                        }
                        None => eprintln!(
                            "display: FIESTA_RESOLUTION={value:?} is not WIDTHxHEIGHT"
                        ),
                    }
                }
            }
            Err(_) => *resolution_test_done = true,
        }
    }

    let Some(action) = display.pending.pop_front() else {
        return;
    };
    match action {
        DisplayAction::SetResolution(resolution) => {
            match validate_resolution(resolution, &display.available) {
                Ok(resolution) => {
                    if window.mode == WindowMode::Windowed {
                        window
                            .resolution
                            .set(resolution.width as f32, resolution.height as f32);
                    } else {
                        let video_mode = on_monitor
                            .and_then(|on_monitor| monitors.get(on_monitor.0).ok())
                            .and_then(|monitor| video_mode_for(monitor, resolution));
                        if let Some(video_mode) = video_mode {
                            window.mode = WindowMode::Fullscreen(
                                MonitorSelection::Current,
                                VideoModeSelection::Specific(video_mode),
                            );
                        } else {
                            window
                                .resolution
                                .set(resolution.width as f32, resolution.height as f32);
                        }
                    }
                    display.resolution = resolution;
                    display.clear_error();
                    if trace_enabled() {
                        println!("display: resolution {resolution} (mode {:?})", window.mode);
                    }
                }
                Err(error) => {
                    eprintln!("display: {error}");
                    display.error = Some(error);
                }
            }
        }
        DisplayAction::EnterFullscreen => {
            if window.mode == WindowMode::Windowed {
                display.saved = Some(WindowedPlacement {
                    resolution: DisplayResolution::from_window(&window),
                    position: window.position,
                });
                window.mode = plan_toggle(window.mode);
                display.mode = DisplayMode::BorderlessFullscreen;
                display.clear_error();
                if trace_enabled() {
                    println!(
                        "display: enter fullscreen, saved {:?}",
                        display.saved
                    );
                }
            }
        }
        DisplayAction::LeaveFullscreen => {
            window.mode = plan_toggle(window.mode);
            display.mode = DisplayMode::Windowed;
            if let Some(saved) = display.saved {
                display.restore = Some(saved);
                display.pending.push_front(DisplayAction::RestoreWindowed);
            }
            display.clear_error();
            if trace_enabled() {
                println!("display: leave fullscreen, restore queued");
            }
        }
        DisplayAction::RestoreWindowed => {
            if let Some(saved) = display.restore.take() {
                if DisplayResolution::from_window(&window) != saved.resolution {
                    window
                        .resolution
                        .set(saved.resolution.width as f32, saved.resolution.height as f32);
                }
                if window.position != saved.position {
                    window.position = saved.position;
                }
                display.resolution = saved.resolution;
                if trace_enabled() {
                    println!(
                        "display: restored {} at {:?}",
                        saved.resolution, saved.position
                    );
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::math::{IVec2, UVec2};
    use bevy::window::{VideoMode, VideoModeSelection, WindowMode};

    fn monitor_with_modes(modes: Vec<(u32, u32)>, scale: f64) -> Monitor {
        Monitor {
            name: Some("test".to_string()),
            physical_width: 1920,
            physical_height: 1080,
            physical_position: IVec2::ZERO,
            refresh_rate_millihertz: Some(60_000),
            scale_factor: scale,
            video_modes: modes
                .into_iter()
                .map(|(width, height)| VideoMode {
                    physical_size: UVec2::new(width, height),
                    bit_depth: 32,
                    refresh_rate_millihertz: 60_000,
                })
                .collect(),
        }
    }

    #[test]
    fn windowed_enters_borderless_fullscreen_on_the_current_monitor() {
        assert_eq!(
            plan_toggle(WindowMode::Windowed),
            WindowMode::BorderlessFullscreen(MonitorSelection::Current)
        );
    }

    #[test]
    fn borderless_fullscreen_returns_to_windowed() {
        assert_eq!(
            plan_toggle(WindowMode::BorderlessFullscreen(MonitorSelection::Current)),
            WindowMode::Windowed
        );
    }

    #[test]
    fn exclusive_fullscreen_returns_to_windowed() {
        assert_eq!(
            plan_toggle(WindowMode::Fullscreen(
                MonitorSelection::Current,
                VideoModeSelection::Current,
            )),
            WindowMode::Windowed
        );
    }

    #[test]
    fn fullscreen_transition_plan_has_one_action_per_change() {
        assert_eq!(
            plan_fullscreen_transition(DisplayMode::Windowed, true),
            Some(DisplayAction::EnterFullscreen)
        );
        assert_eq!(
            plan_fullscreen_transition(DisplayMode::BorderlessFullscreen, false),
            Some(DisplayAction::LeaveFullscreen)
        );
        assert_eq!(
            plan_fullscreen_transition(DisplayMode::Windowed, false),
            None
        );
        assert_eq!(
            plan_fullscreen_transition(DisplayMode::BorderlessFullscreen, true),
            None
        );
    }

    #[test]
    fn monitor_modes_dedupe_refresh_rates_and_sort_descending() {
        let monitor = monitor_with_modes(
            vec![
                (1280, 720),
                (1920, 1080),
                (1920, 1080),
                (2560, 1440),
            ],
            1.0,
        );
        let (list, source) = monitor_resolutions(&monitor);
        assert_eq!(source, ResolutionSource::MonitorVideoModes);
        assert_eq!(
            list,
            vec![
                DisplayResolution::new(2560, 1440),
                DisplayResolution::new(1920, 1080),
                DisplayResolution::new(1280, 720),
            ]
        );
    }

    #[test]
    fn monitor_modes_are_converted_to_logical_pixels() {
        let monitor = monitor_with_modes(vec![(2560, 1440)], 2.0);
        let (list, _) = monitor_resolutions(&monitor);
        assert!(list.contains(&DisplayResolution::new(1280, 720)));
    }

    #[test]
    fn native_only_list_is_a_marked_fallback() {
        let mut monitor = monitor_with_modes(vec![], 1.0);
        monitor.physical_width = 2560;
        monitor.physical_height = 1440;
        let (list, source) = monitor_resolutions(&monitor);
        assert_eq!(source, ResolutionSource::NativeOnlyFallback);
        assert_eq!(list, vec![DisplayResolution::new(2560, 1440)]);
    }

    #[test]
    fn validation_rejects_zero_and_unavailable_resolutions() {
        let available = [DisplayResolution::new(1920, 1080)];
        assert_eq!(
            validate_resolution(DisplayResolution::new(0, 0), &available),
            Err(DisplayError::InvalidResolution {
                requested: DisplayResolution::new(0, 0)
            })
        );
        assert_eq!(
            validate_resolution(DisplayResolution::new(800, 600), &available),
            Err(DisplayError::UnavailableResolution {
                requested: DisplayResolution::new(800, 600),
                available: available.to_vec(),
            })
        );
        assert_eq!(
            validate_resolution(DisplayResolution::new(1920, 1080), &available),
            Ok(DisplayResolution::new(1920, 1080))
        );
    }

    #[test]
    fn fullscreen_resolution_is_queued_for_exclusive_mode() {
        let mut display = DisplaySettings {
            mode: DisplayMode::BorderlessFullscreen,
            resolution: DisplayResolution::new(1024, 768),
            available: vec![DisplayResolution::new(1280, 720)],
            ..default()
        };
        assert_eq!(
            display.apply_resolution(DisplayResolution::new(1280, 720)),
            Ok(())
        );
        assert_eq!(
            display.pending.iter().copied().collect::<Vec<_>>(),
            vec![DisplayAction::SetResolution(DisplayResolution::new(
                1280, 720
            ))]
        );
    }

    #[test]
    fn video_mode_matches_the_logical_resolution() {
        let monitor = monitor_with_modes(vec![(2560, 1440), (1920, 1080)], 2.0);
        let mode = video_mode_for(&monitor, DisplayResolution::new(1280, 720))
            .expect("logical mode");
        assert_eq!(mode.physical_size, UVec2::new(2560, 1440));
    }

    #[test]
    fn set_fullscreen_queues_one_action_and_updates_the_mode() {
        let mut display = DisplaySettings::default();
        display.set_fullscreen(true);
        assert!(display.is_fullscreen());
        assert_eq!(
            display.pending.iter().copied().collect::<Vec<_>>(),
            vec![DisplayAction::EnterFullscreen]
        );
        display.set_fullscreen(true);
        assert_eq!(display.pending.len(), 1);
        display.set_fullscreen(false);
        assert!(!display.is_fullscreen());
        assert_eq!(
            display.pending.iter().copied().collect::<Vec<_>>(),
            vec![
                DisplayAction::EnterFullscreen,
                DisplayAction::LeaveFullscreen
            ]
        );
    }

    #[test]
    fn resolution_string_parsing_is_total() {
        assert_eq!(
            parse_resolution("1920x1080"),
            Some(DisplayResolution::new(1920, 1080))
        );
        assert_eq!(
            parse_resolution("1280X720"),
            Some(DisplayResolution::new(1280, 720))
        );
        assert_eq!(parse_resolution("1920"), None);
        assert_eq!(parse_resolution("x"), None);
    }
}
