//! Map BGM playback from `MapViewInfo` (M8.3, `docs/specs/M8.3.md` 3.3).
//!
//! The playlist follows T3: tracks 01..03 once in order, `BGMDlyTime` pause
//! between different tracks, cyclic; a single track loops seamlessly.
//! `PlaybackMode::Despawn` reports a finished track via entity despawn.

use bevy::audio::{AudioPlayer, AudioSource, PlaybackSettings, Volume};
use bevy::prelude::*;

use fiesta_audio::{BgmRefState, BgmTrack, bgm_delay_secs, load_bgm_file, plan_bgm};

use crate::ambience::SoundAssets;
use crate::{SceneArgs, ShnGameData};

/// BGM state of the currently loaded map.
#[derive(Resource, Default)]
pub struct MapBgm {
    pub map_key: String,
    pub tracks: Vec<BgmTrack>,
    pub position: usize,
    pub playing: Option<Entity>,
    /// Time (Bevy `Time`) when the next track starts; `None` while a track
    /// runs or while the playlist waits for nothing.
    pub next_at: Option<f32>,
    /// Raw `BGMDlyTime` of the row; T2 reads it as milliseconds.
    /// (M8.3 3.3 does not carry the raw value in the struct, but
    /// `update_map_bgm` needs it for `bgm_delay_secs`; see the report.)
    pub delay_raw: u16,
}

fn trace() -> bool {
    std::env::var_os("AUDIO_TRACE").is_some()
}

/// OnEnter(AppMode::Map), chained after `enter_map_ambience` (which builds
/// `SoundAssets`). Mirrors the ambience lifecycle.
pub fn enter_map_bgm(
    mut bgm: ResMut<MapBgm>,
    sound_assets: Option<Res<SoundAssets>>,
    args: Res<SceneArgs>,
    shn: Res<ShnGameData>,
    time: Res<Time>,
) {
    bgm.map_key.clear();
    bgm.tracks.clear();
    bgm.position = 0;
    bgm.playing = None;
    bgm.next_at = None;
    bgm.delay_raw = 0;
    if args.no_audio {
        return;
    }
    let Some(sound_assets) = sound_assets else {
        return;
    };
    let Some(map_path) = args.map.as_ref() else {
        return;
    };
    let Some(map_key) = map_path.file_stem().and_then(|stem| stem.to_str()) else {
        return;
    };
    let playlist = match load_bgm_file(&shn.root, map_key, shn.encoding) {
        Ok(Some(playlist)) => playlist,
        Ok(None) => {
            if trace() {
                println!("bgm: table {map_key} missing");
            }
            return;
        }
        Err(err) => {
            eprintln!("bgm: table {map_key}: {err}");
            return;
        }
    };
    bgm.map_key = playlist.map_key.clone();
    bgm.delay_raw = playlist.delay_raw;
    for track in plan_bgm(&playlist, &sound_assets.index) {
        match track.state {
            BgmRefState::Skipped => continue,
            BgmRefState::Unresolved => {
                if trace() {
                    println!("bgm: skip {} (unresolved)", track.reference);
                }
                continue;
            }
            BgmRefState::Resolved | BgmRefState::ResolvedStem => {}
        }
        if track.resolved.is_none() {
            continue;
        }
        bgm.tracks.push(track);
    }
    if bgm.tracks.is_empty() {
        if trace() {
            println!("bgm: table {map_key} has no playable track");
        }
        return;
    }
    bgm.next_at = Some(time.elapsed_secs());
    if trace() {
        println!(
            "bgm: table {} tracks={} delay={} vol={}",
            playlist.map_key,
            bgm.tracks.len(),
            playlist.delay_raw,
            playlist.volume_raw
        );
    }
}

/// Per frame in `AppMode::Map`: starts the next track when due and detects a
/// finished track through the despawn of its entity.
pub fn update_map_bgm(
    mut commands: Commands,
    mut bgm: ResMut<MapBgm>,
    mut audio: ResMut<Assets<AudioSource>>,
    sound_assets: Option<Res<SoundAssets>>,
    time: Res<Time>,
    voices: Query<Entity, With<AudioPlayer>>,
) {
    let Some(sound_assets) = sound_assets else {
        return;
    };
    if bgm.tracks.is_empty() {
        return;
    }
    let now = time.elapsed_secs();

    if let Some(playing) = bgm.playing {
        if !voices.iter().any(|entity| entity == playing) {
            bgm.playing = None;
            if bgm.tracks.len() > 1 {
                bgm.next_at = Some(now + bgm_delay_secs(bgm.delay_raw));
            } else {
                // TWEAK (M8.3): T3 Playlist - a single track loops seamlessly;
                // BGMDlyTime only separates different tracks.
                bgm.next_at = Some(now);
            }
        }
    }

    if bgm.next_at.is_some_and(|at| now >= at) {
        bgm.next_at = None;
        let index = bgm.position % bgm.tracks.len();
        let (reference, gain, resolved) = {
            let track = &bgm.tracks[index];
            (track.reference.clone(), track.gain, track.resolved.clone())
        };
        let Some(relative) = resolved else {
            // A source that lost its resolution is not retried; drop it and
            // continue with the rest of the playlist.
            bgm.tracks.remove(index);
            if bgm.tracks.is_empty() {
                return;
            }
            bgm.position %= bgm.tracks.len();
            bgm.next_at = Some(now);
            return;
        };
        match std::fs::read(sound_assets.ressound.join(&relative)) {
            Ok(data) => {
                let handle = audio.add(AudioSource { bytes: data.into() });
                let entity = commands
                    .spawn((
                        AudioPlayer::new(handle),
                        PlaybackSettings::DESPAWN.with_volume(Volume::Linear(gain)),
                    ))
                    .id();
                bgm.playing = Some(entity);
                if trace() {
                    println!("bgm: play {reference} gain={gain:.2}");
                }
                bgm.position = (index + 1) % bgm.tracks.len();
                if trace() && bgm.tracks.len() > 1 {
                    // TWEAK (M8.3): T3 Playlist - announce the cycle's next
                    // track and its authored pause at start of the current one.
                    let next = &bgm.tracks[bgm.position];
                    println!(
                        "bgm: next {} after {} (in {:.2}s)",
                        next.reference,
                        bgm.delay_raw,
                        bgm_delay_secs(bgm.delay_raw)
                    );
                }
            }
            Err(err) => {
                if trace() {
                    println!("bgm: skip {reference} ({err})");
                }
                bgm.tracks[index].resolved = None;
                bgm.next_at = Some(now);
            }
        }
    }
}

/// OnExit(AppMode::Map): stop the running track and reset the state.
pub fn exit_map_bgm(mut commands: Commands, mut bgm: ResMut<MapBgm>) {
    if let Some(playing) = bgm.playing.take() {
        if trace() && !bgm.tracks.is_empty() {
            let last = if bgm.position == 0 {
                bgm.tracks.len() - 1
            } else {
                bgm.position - 1
            };
            println!("bgm: stop {}", bgm.tracks[last].reference);
        }
        commands.entity(playing).despawn();
    }
    bgm.tracks.clear();
    bgm.map_key.clear();
    bgm.position = 0;
    bgm.next_at = None;
    bgm.delay_raw = 0;
}
