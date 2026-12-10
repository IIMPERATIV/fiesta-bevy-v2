//! Shared one-shot sound service for authored UI events (AUDIO-003).
//!
//! The account UI emits a typed request; this module owns resolution through
//! `SoundIndex`, the client root and the shared UI volume. One-shots use
//! `PlaybackSettings::DESPAWN` and never loop.
//!
//! `menu_ambience` is the user-requested non-vanilla looping menu bed
//! (AUDIO-009) and shares the same client index and UI volume.

pub mod menu_ambience;

pub use menu_ambience::{
    AmbientGain, AmbientTrack, MenuAmbienceConfig, MenuAmbiencePlugin, MenuAmbienceRequest,
    MenuAmbienceScene, MenuAmbienceState, ResolvedAmbientTrack, resolve_ambient_tracks,
};


use std::path::PathBuf;
use std::sync::Arc;

use bevy::audio::{AudioPlayer, AudioSource, PlaybackSettings, Volume};
use bevy::prelude::*;
use fiesta_audio::SoundIndex;

use crate::scene_events::AccountReady;

/// The authored click file used by buttons and input boxes.
pub const UI_CLICK_FILE: &str = "SFX_CLICK.wav";

/// One-shots are handed to the mixer at this rate. The authored UI sounds are
/// mostly 22.05 kHz; resampling them once avoids `rodio`'s linear-interpolation
/// aliases at the device rate (AUDIO-003).
const SFX_PLAYBACK_RATE: u32 = 48_000;

#[derive(Resource, Clone, Debug)]
pub struct SfxConfig {
    pub client: PathBuf,
    pub enabled: bool,
    pub volume: f32,
    /// Authored click file; override for A/B playback checks.
    pub click_file: String,
}

#[derive(Message, Clone, Debug, PartialEq)]
pub enum SfxRequest {
    /// Authored click on a UI button or input box.
    UiClick,
    /// Resolve and play one authored file by name.
    File(String),
    /// Shared UI volume, clamped to 0..1.
    SetVolume(f32),
}

#[derive(Resource, Debug)]
pub struct SfxState {
    pub index: Option<SoundIndex>,
    pub client: PathBuf,
    pub enabled: bool,
    pub ready: bool,
    pub volume: f32,
    pub click_file: String,
    pub unresolved: Vec<String>,
}

impl Default for SfxState {
    fn default() -> Self {
        Self {
            index: None,
            client: PathBuf::new(),
            enabled: false,
            ready: false,
            volume: 1.0,
            click_file: UI_CLICK_FILE.to_owned(),
            unresolved: Vec::new(),
        }
    }
}

pub struct SfxPlugin;

impl Plugin for SfxPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<SfxRequest>()
            .init_resource::<SfxState>()
            .add_systems(Startup, init_sfx)
            .add_systems(Update, (mark_ready, handle_sfx_requests).chain());
    }
}

fn init_sfx(config: Option<Res<SfxConfig>>, mut state: ResMut<SfxState>) {
    let Some(config) = config else {
        return;
    };
    state.client = config.client.clone();
    state.enabled = config.enabled;
    state.volume = config.volume.clamp(0.0, 1.0);
    state.click_file = config.click_file.clone();
    if !config.enabled {
        return;
    }
    match SoundIndex::build(&config.client.join("ressound")) {
        Ok(index) => state.index = Some(index),
        Err(error) => eprintln!("sfx: index {}: {error}", config.client.display()),
    }
}

fn mark_ready(mut ready: MessageReader<AccountReady>, mut state: ResMut<SfxState>) {
    if ready.read().next().is_some() {
        state.ready = true;
    }
}

fn handle_sfx_requests(
    mut requests: MessageReader<SfxRequest>,
    mut state: ResMut<SfxState>,
    mut commands: Commands,
    mut sources: ResMut<Assets<AudioSource>>,
) {
    for request in requests.read() {
        match request {
            SfxRequest::SetVolume(volume) => state.volume = volume.clamp(0.0, 1.0),
            SfxRequest::UiClick => {
                let file = state.click_file.clone();
                play_file(&file, &mut state, &mut commands, &mut sources);
            }
            SfxRequest::File(file) => play_file(file, &mut state, &mut commands, &mut sources),
        }
    }
}

fn play_file(
    reference: &str,
    state: &mut SfxState,
    commands: &mut Commands,
    sources: &mut Assets<AudioSource>,
) {
    if !state.enabled || !state.ready {
        return;
    }
    let resolved = match state
        .index
        .as_ref()
        .and_then(|index| index.resolve(reference))
    {
        Some(path) => path,
        None => {
            eprintln!("sfx: unresolved {reference}");
            state.unresolved.push(reference.to_owned());
            return;
        }
    };
    let path = state.client.join("ressound").join(resolved);
    let bytes = match std::fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) => {
            eprintln!("sfx: read {}: {error}", path.display());
            return;
        }
    };
    let bytes = match fiesta_audio::resample_wav_pcm16(&bytes, SFX_PLAYBACK_RATE) {
        Ok(Some(resampled)) => resampled,
        Ok(None) => bytes,
        Err(error) => {
            eprintln!("sfx: resample {}: {error}", path.display());
            bytes
        }
    };
    if std::env::var_os("AUDIO_TRACE").is_some() {
        println!("sfx: {}", path.display());
    }
    let handle = sources.add(AudioSource {
        bytes: Arc::from(bytes.into_boxed_slice()),
    });
    commands.spawn((
        AudioPlayer::new(handle),
        PlaybackSettings::DESPAWN.with_volume(Volume::Linear(state.volume)),
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn click_resolves_the_authored_interface_file() {
        let dir = std::env::temp_dir().join(format!(
            "fiesta-sfx-click-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("Interface")).unwrap();
        std::fs::write(dir.join("Interface").join(UI_CLICK_FILE), b"x").unwrap();
        let index = SoundIndex::build(&dir).unwrap();
        assert_eq!(
            index.resolve(UI_CLICK_FILE),
            Some(PathBuf::from("Interface").join(UI_CLICK_FILE))
        );
        let _ = std::fs::remove_dir_all(dir);
    }
}
