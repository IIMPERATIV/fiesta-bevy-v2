//! Map ambience playback (M8.2, `docs/specs/M8.2.md`).
//!
//! `AmbienceSound` rows are interpreted in `fiesta-audio`; this module owns
//! the map lifecycle and the bevy_audio playback. Quellen werden erst beim
//! Betreten ihrer Zone gespawnt und beim Verlassen wieder despawned (T3),
//! `acFileName1..3` laufen parallel als Loops (T5).

use std::path::{Path, PathBuf};

use bevy::audio::{AudioPlayer, AudioSource, PlaybackSettings, Volume};
use bevy::prelude::*;

use fiesta_audio::{
    AmbienceSound, AudioError, SoundIndex, SoundRefState, is_shell_link, load_ambience_file,
    parse_mp3, parse_wav, plan_ambience, world_to_map,
};
use fiesta_shn::ShnEncoding;

use crate::{Player, SceneArgs, ShnGameData};

/// Once per run: the name index over `<client>/ressound`.
#[derive(Resource)]
pub struct SoundAssets {
    pub index: SoundIndex,
    pub ressound: PathBuf,
}

/// Ambience state of the currently loaded map.
#[derive(Resource, Default)]
pub struct MapAmbience {
    pub map_key: String,
    pub sounds: Vec<AmbienceSound>,
    /// Parallel to `sounds`; `Some` while the source is playing.
    pub playing: Vec<Option<Entity>>,
}

/// Marker of one playing source.
#[derive(Component)]
pub struct AmbienceEmitter {
    // Part of the M8.2 3.2 interface; the live state is `MapAmbience.playing`.
    #[allow(dead_code)]
    pub sound: usize,
}

/// The final `setup_map` camera target. Listener fallback for NIF-only maps
/// like Eld, which have no player (`setup_map` comment).
#[derive(Resource)]
pub struct MapCameraTarget(pub Vec3);

fn trace() -> bool {
    std::env::var_os("AUDIO_TRACE").is_some()
}

/// OnEnter(AppMode::Map), chained after `setup_map`.
///
/// 1. map_key is the SHMD stem (`setup_map`'s `map_name`).
/// 2. `AmbienceSound\<map_key>.shn` case-insensitively, `None` = one log line.
/// 3. `plan_ambience`, then skip rules for empty/foreign/unreadable sources.
pub fn setup_ambience(
    commands: &mut Commands,
    sound_assets: &SoundAssets,
    audio: &mut Assets<AudioSource>,
    ambience: &mut MapAmbience,
    map_key: &str,
    shn_root: &Path,
    encoding: ShnEncoding,
) -> Result<(), AudioError> {
    // The signature is fixed by M8.2 3.2; nothing is spawned before
    // `update_ambience` confirms a zone, so both stay unused here.
    let _ = (&commands, &audio);
    ambience.map_key.clear();
    ambience.sounds.clear();
    ambience.playing.clear();

    let ambience_dir = shn_root.join("AmbienceSound");
    let Some(table) = load_ambience_file(&ambience_dir, map_key, encoding)? else {
        if trace() {
            println!("ambience: table {map_key} missing");
        }
        return Ok(());
    };
    ambience.map_key = table.map_key.clone();

    let planned = plan_ambience(&table, &sound_assets.index);
    let unresolved = planned
        .iter()
        .filter(|sound| sound.state == SoundRefState::Unresolved)
        .count();
    let mut skipped_empty = 0usize;
    let mut skipped_foreign = 0usize;

    for sound in planned {
        if matches!(
            sound.state,
            SoundRefState::Skipped | SoundRefState::Unresolved
        ) {
            continue;
        }
        let Some(relative) = sound.resolved.clone() else {
            continue;
        };
        let path = sound_assets.ressound.join(&relative);
        let data = match std::fs::read(&path) {
            Ok(data) => data,
            Err(err) => {
                if trace() {
                    println!(
                        "ambience: skip {}:{} {} ({err})",
                        sound.row_index, sound.name, sound.reference
                    );
                }
                continue;
            }
        };
        if is_shell_link(&data) {
            skipped_foreign += 1;
            if trace() {
                println!(
                    "ambience: skip {}:{} {} foreign",
                    sound.row_index, sound.name, sound.reference
                );
            }
            continue;
        }
        let extension = path
            .extension()
            .and_then(|extension| extension.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if extension == "wav" {
            match parse_wav(&data) {
                Ok(wav) if wav.is_empty() => {
                    skipped_empty += 1;
                    if trace() {
                        println!(
                            "ambience: skip {}:{} {} empty",
                            sound.row_index, sound.name, sound.reference
                        );
                    }
                    continue;
                }
                Ok(_) => {}
                Err(err) => {
                    if trace() {
                        println!(
                            "ambience: skip {}:{} {} ({err})",
                            sound.row_index, sound.name, sound.reference
                        );
                    }
                    continue;
                }
            }
        } else if extension == "mp3" && parse_mp3(&data).is_err() {
            if trace() {
                println!(
                    "ambience: skip {}:{} {} (no MPEG frame)",
                    sound.row_index, sound.name, sound.reference
                );
            }
            continue;
        }

        ambience.sounds.push(sound);
        ambience.playing.push(None);
    }

    if trace() {
        println!(
            "ambience: table {} rows={} sources={} unresolved={} skipped_empty={} skipped_foreign={}",
            table.map_key,
            table.rows.len(),
            ambience.sounds.len(),
            unresolved,
            skipped_empty,
            skipped_foreign
        );
    }
    Ok(())
}

/// Bevy system for `OnEnter(AppMode::Map)`. Builds the sound index lazily so
/// `--nif`/`--menu` runs never scan `ressound`, and honours `--no-audio`.
pub fn enter_map_ambience(
    mut commands: Commands,
    mut audio: ResMut<Assets<AudioSource>>,
    mut ambience: ResMut<MapAmbience>,
    sound_assets: Option<Res<SoundAssets>>,
    args: Res<SceneArgs>,
    shn: Res<ShnGameData>,
) {
    if args.no_audio {
        return;
    }
    let Some(map_path) = args.map.as_ref() else {
        return;
    };
    let Some(map_key) = map_path.file_stem().and_then(|stem| stem.to_str()) else {
        return;
    };
    let result = match sound_assets {
        Some(assets) => setup_ambience(
            &mut commands,
            &assets,
            &mut audio,
            &mut ambience,
            map_key,
            &shn.root,
            shn.encoding,
        ),
        None => {
            let ressound = args.client.join("ressound");
            match SoundIndex::build(&ressound) {
                Ok(index) => {
                    let assets = SoundAssets {
                        index,
                        ressound,
                    };
                    let result = setup_ambience(
                        &mut commands,
                        &assets,
                        &mut audio,
                        &mut ambience,
                        map_key,
                        &shn.root,
                        shn.encoding,
                    );
                    commands.insert_resource(assets);
                    result
                }
                Err(err) => {
                    eprintln!("ambience: sound index {}: {err}", ressound.display());
                    return;
                }
            }
        }
    };
    if let Err(err) = result {
        eprintln!("ambience: table {map_key}: {err}");
    }
}

/// Per frame in `AppMode::Map`: gatet die Quellen gegen den Listener und
/// spawnt/despawnt die Loops (T3). `AUDIO_TRACE=1` loggt Listener und jeden
/// Zustandswechsel.
pub fn update_ambience(
    mut commands: Commands,
    mut ambience: ResMut<MapAmbience>,
    mut audio: ResMut<Assets<AudioSource>>,
    sound_assets: Option<Res<SoundAssets>>,
    listener: Query<&Transform, With<Player>>,
    camera_target: Res<MapCameraTarget>,
) {
    let Some(sound_assets) = sound_assets else {
        return;
    };
    let (world, via) = match listener.iter().next() {
        Some(transform) => (transform.translation, "player"),
        None => (camera_target.0, "camera-target"),
    };
    let point = world_to_map([world.x, world.y, world.z]);
    if trace() {
        println!(
            "ambience: listener map=({:.0}, {:.0}) via={via}",
            point[0], point[1]
        );
    }

    for index in 0..ambience.sounds.len() {
        // TWEAK (M8.2): T3 Schwellen-Gating - innerhalb der Zone volle
        // dwVolume-Lautstaerke, ausserhalb 0. Die Daten enthalten kein
        // Distanz-/Daempfungsfeld; eine Kurve waere erfunden.
        // TWEAK (M8.2): T4 eSoundType - 0 und 1 verhalten sich identisch
        // (Loop der ganzen Quelle); die Semantik ist nicht belegt, der
        // Rohwert bleibt in AmbienceSound.sound_type erhalten.
        let active = ambience.sounds[index].zone.contains(point);
        let playing = ambience.playing[index].is_some();
        if active && !playing {
            let (row_index, name, reference, gain, resolved) = {
                let sound = &ambience.sounds[index];
                (
                    sound.row_index,
                    sound.name.clone(),
                    sound.reference.clone(),
                    sound.gain,
                    sound.resolved.clone(),
                )
            };
            let Some(relative) = resolved else {
                continue;
            };
            let data = match std::fs::read(sound_assets.ressound.join(&relative)) {
                Ok(data) => data,
                Err(err) => {
                    if trace() {
                        println!("ambience: skip {row_index}:{name} {reference} ({err})");
                    }
                    // Keep the state honest: a source that cannot be read is
                    // not retried every frame, and no replacement is chosen.
                    ambience.sounds[index].resolved = None;
                    continue;
                }
            };
            let handle = audio.add(AudioSource { bytes: data.into() });
            let entity = commands
                .spawn((
                    AudioPlayer::new(handle),
                    PlaybackSettings::LOOP.with_volume(Volume::Linear(gain)),
                    AmbienceEmitter { sound: index },
                ))
                .id();
            ambience.playing[index] = Some(entity);
            if trace() {
                println!("ambience: play {row_index}:{name} {reference} gain={gain:.2}");
            }
        } else if !active && playing {
            if let Some(entity) = ambience.playing[index].take() {
                commands.entity(entity).despawn();
            }
            let sound = &ambience.sounds[index];
            if trace() {
                println!(
                    "ambience: stop {}:{} {}",
                    sound.row_index, sound.name, sound.reference
                );
            }
        }
    }
}

/// OnExit(AppMode::Map): stop every playing source and reset the state.
pub fn teardown_ambience(commands: &mut Commands, ambience: &mut MapAmbience) {
    for entity in ambience.playing.drain(..).flatten() {
        commands.entity(entity).despawn();
    }
    ambience.sounds.clear();
    ambience.map_key.clear();
}

pub fn exit_map_ambience(mut commands: Commands, mut ambience: ResMut<MapAmbience>) {
    teardown_ambience(&mut commands, &mut ambience);
}
