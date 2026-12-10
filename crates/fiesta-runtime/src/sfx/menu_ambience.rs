//! User-requested non-vanilla menu ambient bed (AUDIO-009).
//!
//! The authored account menu has BGM plus the `EFX_Total_master.mp3` sting and
//! no ambient layer. The user wants two looping ambient tracks per menu scene
//! at 50% linear gain. This module owns the typed service; `game/` supplies
//! the authored track lists and the scene transitions. See
//! `docs/tasks/audio/ToDo/AUDIO-009-menu-ambient-loops.md`.
//!
//! This is a documented deviation from the original client, not a fidelity
//! task. The tracks are resolved through `fiesta_audio::SoundIndex`; no path is
//! hardcoded outside the client root.

use std::path::PathBuf;
use std::sync::Arc;

use bevy::audio::{AudioPlayer, AudioSink, AudioSource, PlaybackSettings, Volume};
use bevy::prelude::*;
use fiesta_audio::SoundIndex;

use crate::scene_events::AccountReady;

use super::SfxState;

/// A menu scene with an ambient bed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuAmbienceScene {
    Login,
    CharSelect,
}

/// One authored ambient loop and its linear gain.
#[derive(Clone, Debug, PartialEq)]
pub struct AmbientTrack {
    pub reference: String,
    pub gain: f32,
}

impl AmbientTrack {
    pub fn new(reference: impl Into<String>, gain: f32) -> Self {
        Self {
            reference: reference.into(),
            gain: gain.clamp(0.0, 1.0),
        }
    }
}

/// Authored track list per menu scene. The game owns this resource.
#[derive(Resource, Clone, Debug)]
pub struct MenuAmbienceConfig {
    pub client: PathBuf,
    pub enabled: bool,
    pub login: Vec<AmbientTrack>,
    pub charselect: Vec<AmbientTrack>,
}

/// A typed scene request for the ambient service.
#[derive(Message, Clone, Debug, PartialEq)]
pub enum MenuAmbienceRequest {
    /// Replace the current bed with the scene's authored pair.
    Scene(MenuAmbienceScene),
    /// Stop the current bed. Called on scene exit.
    Stop,
}

/// Resolved track, relative to `ressound/`.
#[derive(Clone, Debug, PartialEq)]
pub struct ResolvedAmbientTrack {
    pub reference: String,
    pub path: PathBuf,
    pub gain: f32,
}

/// Authored gain stored on the loop entity so a shared UI volume change can be
/// applied without restarting the loop.
#[derive(Component, Clone, Copy, Debug)]
pub struct AmbientGain(pub f32);

#[derive(Resource, Debug, Default)]
pub struct MenuAmbienceState {
    pub index: Option<SoundIndex>,
    pub client: PathBuf,
    pub enabled: bool,
    pub ready: bool,
    pub scene: Option<MenuAmbienceScene>,
    pub entities: Vec<Entity>,
    pub unresolved: Vec<String>,
}

pub struct MenuAmbiencePlugin;

impl Plugin for MenuAmbiencePlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<MenuAmbienceRequest>()
            .init_resource::<MenuAmbienceState>()
            .add_systems(Startup, init_menu_ambience)
            .add_systems(
                Update,
                (
                    start_on_account_ready,
                    handle_menu_ambience_requests,
                    sync_menu_ambience_volume,
                )
                    .chain(),
            );
    }
}

fn init_menu_ambience(
    config: Option<Res<MenuAmbienceConfig>>,
    mut state: ResMut<MenuAmbienceState>,
) {
    let Some(config) = config else {
        return;
    };
    state.client = config.client.clone();
    state.enabled = config.enabled;
    if !config.enabled {
        return;
    }
    match SoundIndex::build(&config.client.join("ressound")) {
        Ok(index) => state.index = Some(index),
        Err(error) => {
            eprintln!(
                "menu ambience: index {}: {error}",
                config.client.display()
            );
        }
    }
}

fn start_on_account_ready(
    mut ready: MessageReader<AccountReady>,
    mut requests: MessageWriter<MenuAmbienceRequest>,
    mut state: ResMut<MenuAmbienceState>,
) {
    if state.ready || ready.read().next().is_none() {
        return;
    }
    state.ready = true;
    if !state.enabled {
        return;
    }
    requests.write(MenuAmbienceRequest::Scene(MenuAmbienceScene::Login));
}

fn handle_menu_ambience_requests(
    mut requests: MessageReader<MenuAmbienceRequest>,
    config: Option<Res<MenuAmbienceConfig>>,
    sfx: Option<Res<SfxState>>,
    mut state: ResMut<MenuAmbienceState>,
    mut commands: Commands,
    mut sources: ResMut<Assets<AudioSource>>,
) {
    let Some(config) = config else {
        return;
    };
    for request in requests.read() {
        match request {
            MenuAmbienceRequest::Stop => stop_current(&mut state, &mut commands),
            MenuAmbienceRequest::Scene(scene) => {
                if !state.enabled || !state.ready {
                    continue;
                }
                let tracks = match scene {
                    MenuAmbienceScene::Login => &config.login,
                    MenuAmbienceScene::CharSelect => &config.charselect,
                };
                stop_current(&mut state, &mut commands);
                state.scene = Some(*scene);
                let ui_volume = sfx.as_ref().map(|state| state.volume).unwrap_or(1.0);
                let (resolved, unresolved) = match state.index.as_ref() {
                    Some(index) => resolve_ambient_tracks(tracks, index),
                    None => (
                        Vec::new(),
                        tracks
                            .iter()
                            .map(|track| track.reference.clone())
                            .collect(),
                    ),
                };
                for reference in unresolved {
                    eprintln!("menu ambience: unresolved {reference}");
                    state.unresolved.push(reference);
                }
                for track in resolved {
                    play_track(
                        *scene,
                        &track,
                        ui_volume,
                        &mut state,
                        &mut commands,
                        &mut sources,
                    );
                }
            }
        }
    }
}

fn stop_current(state: &mut MenuAmbienceState, commands: &mut Commands) {
    let Some(scene) = state.scene.take() else {
        for entity in state.entities.drain(..) {
            commands.entity(entity).despawn();
        }
        return;
    };
    for entity in state.entities.drain(..) {
        commands.entity(entity).despawn();
    }
    println!("menu ambience: scene={scene:?} stop");
}

fn play_track(
    scene: MenuAmbienceScene,
    track: &ResolvedAmbientTrack,
    ui_volume: f32,
    state: &mut MenuAmbienceState,
    commands: &mut Commands,
    sources: &mut Assets<AudioSource>,
) {
    let path = state.client.join("ressound").join(&track.path);
    let bytes = match std::fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) => {
            eprintln!("menu ambience: read {}: {error}", path.display());
            state.unresolved.push(track.reference.clone());
            return;
        }
    };
    let gain = (track.gain * ui_volume).clamp(0.0, 1.0);
    println!(
        "menu ambience: scene={scene:?} track={} gain={:.2} loop=true play",
        track.reference, gain
    );
    let handle = sources.add(AudioSource {
        bytes: Arc::from(bytes.into_boxed_slice()),
    });
    let entity = commands
        .spawn((
            AudioPlayer::new(handle),
            PlaybackSettings::LOOP.with_volume(Volume::Linear(gain)),
            AmbientGain(track.gain),
        ))
        .id();
    state.entities.push(entity);
}

/// Keep the loops on the shared UI volume. The initial volume is applied in
/// `PlaybackSettings`; this only reacts to later `SfxRequest::SetVolume` calls.
fn sync_menu_ambience_volume(
    sfx: Option<Res<SfxState>>,
    state: Res<MenuAmbienceState>,
    mut sinks: Query<(&mut AudioSink, &AmbientGain)>,
) {
    let Some(sfx) = sfx else {
        return;
    };
    if !state.enabled || !sfx.is_changed() {
        return;
    }
    for entity in &state.entities {
        if let Ok((mut sink, gain)) = sinks.get_mut(*entity) {
            sink.set_volume(Volume::Linear((gain.0 * sfx.volume).clamp(0.0, 1.0)));
        }
    }
}

/// Resolve every authored track through the client index. Missing names stay
/// visible in the second return value instead of being skipped silently.
pub fn resolve_ambient_tracks(
    tracks: &[AmbientTrack],
    index: &SoundIndex,
) -> (Vec<ResolvedAmbientTrack>, Vec<String>) {
    let mut resolved = Vec::new();
    let mut unresolved = Vec::new();
    for track in tracks {
        match index.resolve(&track.reference) {
            Some(path) => resolved.push(ResolvedAmbientTrack {
                reference: track.reference.clone(),
                path,
                gain: track.gain,
            }),
            None => unresolved.push(track.reference.clone()),
        }
    }
    (resolved, unresolved)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "fiesta-menu-ambience-{}-{name}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn touch(dir: &PathBuf, relative: &str) {
        std::fs::write(dir.join(relative), b"x").unwrap();
    }

    #[test]
    fn resolves_both_login_tracks_with_the_authored_gain() {
        let dir = temp_dir("login");
        touch(&dir, "sfx_Sky wind-02.wav");
        touch(&dir, "SFX_EldpPri01.wav");
        let index = SoundIndex::build(&dir).unwrap();
        let tracks = vec![
            AmbientTrack::new("sfx_Sky wind-02.wav", 0.5),
            AmbientTrack::new("SFX_EldpPri01.wav", 0.5),
        ];

        let (resolved, unresolved) = resolve_ambient_tracks(&tracks, &index);

        assert!(unresolved.is_empty());
        assert_eq!(resolved.len(), 2);
        assert_eq!(resolved[0].path, PathBuf::from("sfx_Sky wind-02.wav"));
        assert_eq!(resolved[0].gain, 0.5);
        assert_eq!(resolved[1].path, PathBuf::from("SFX_EldpPri01.wav"));
        assert_eq!(resolved[1].gain, 0.5);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn missing_track_is_marked_not_skipped_silently() {
        let dir = temp_dir("missing");
        let index = SoundIndex::build(&dir).unwrap();
        let tracks = vec![AmbientTrack::new("does-not-exist.wav", 0.5)];

        let (resolved, unresolved) = resolve_ambient_tracks(&tracks, &index);

        assert!(resolved.is_empty());
        assert_eq!(unresolved, vec!["does-not-exist.wav".to_owned()]);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn gain_is_clamped_to_the_linear_range() {
        assert_eq!(AmbientTrack::new("x.wav", 1.5).gain, 1.0);
        assert_eq!(AmbientTrack::new("x.wav", -0.5).gain, 0.0);
    }
}
