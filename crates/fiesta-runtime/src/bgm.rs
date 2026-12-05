//! BGM playback from `MapViewInfo` (AUDIO-002).
//!
//! The authored playlist is `BGM_Name_01..03`, `BGMDlyTime`, `BGMVol` in
//! `ressystem/MapViewInfo.shn`. The pure state machine below owns track order,
//! skipping and delay; the Bevy systems only turn the current track into an
//! `AudioPlayer` entity.
//!
//! T1/T2 stay the marked fallbacks from `fiesta-audio::bgm` until AUDIO-005
//! measures them. No track name is repaired.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use bevy::audio::{AudioPlayer, AudioSink, AudioSource, PlaybackSettings, Volume};
use bevy::prelude::*;
use fiesta_audio::{
    AudioError, BgmPlaylist, BgmRefState, BgmTrack, SoundIndex, bgm_delay_secs, bgm_gain,
    load_bgm_file, plan_bgm,
};
use fiesta_shn::ShnEncoding;

/// Client root and the initial BGM request.
#[derive(Resource, Clone, Debug)]
pub struct BgmConfig {
    pub client: PathBuf,
    /// Map key for `MapViewInfo`; wins over `menu_track` when set.
    pub map: Option<String>,
    /// Single authored track for menu screens (for example `title01.mp3`).
    pub menu_track: Option<String>,
    pub enabled: bool,
}

/// A map or menu screen asks for a new BGM source.
#[derive(Message, Clone, Debug)]
pub enum BgmRequest {
    Map(String),
    Track(String),
    Stop,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BgmPhase {
    #[default]
    Idle,
    Playing,
    Delay,
}

/// Runtime state. The pure methods are used by the playback system and tests.
#[derive(Resource, Debug, Default)]
pub struct BgmState {
    pub phase: BgmPhase,
    pub tracks: Vec<BgmTrack>,
    pub index: usize,
    pub delay_secs: f32,
    pub gain: f32,
    pub timer: f32,
    pub entity: Option<Entity>,
    pub client: PathBuf,
    pub current: Option<String>,
    pub unresolved: Vec<String>,
}

impl BgmState {
    /// Build from one authored `MapViewInfo` row.
    pub fn from_playlist(playlist: &BgmPlaylist, index: &SoundIndex, client: PathBuf) -> Self {
        let tracks = plan_bgm(playlist, index);
        let unresolved = tracks
            .iter()
            .filter(|track| track.state == BgmRefState::Unresolved)
            .map(|track| track.reference.clone())
            .collect();
        Self {
            phase: BgmPhase::Idle,
            tracks,
            index: 0,
            delay_secs: bgm_delay_secs(playlist.delay_raw),
            gain: bgm_gain(playlist.volume_raw),
            timer: 0.0,
            entity: None,
            client,
            current: None,
            unresolved,
        }
    }

    /// Build from a single resolved menu track.
    pub fn from_track(reference: String, resolved: PathBuf, client: PathBuf) -> Self {
        Self {
            phase: BgmPhase::Idle,
            tracks: vec![BgmTrack {
                index: 0,
                reference,
                resolved: Some(resolved),
                state: BgmRefState::Resolved,
                gain: 1.0,
            }],
            index: 0,
            delay_secs: 0.0,
            gain: 1.0,
            timer: 0.0,
            entity: None,
            client,
            current: None,
            unresolved: Vec::new(),
        }
    }

    /// Advance to the next playable track. Empty and unresolved tracks are
    /// skipped; unresolved names stay visible in `unresolved`. A fully
    /// unplayable list is Idle.
    pub fn next_track(&mut self) -> Option<BgmTrack> {
        if self.tracks.is_empty() {
            self.phase = BgmPhase::Idle;
            return None;
        }
        for _ in 0..self.tracks.len() {
            let track = self.tracks.get(self.index)?.clone();
            self.index = (self.index + 1) % self.tracks.len();
            if track.resolved.is_none() {
                continue;
            }
            self.phase = BgmPhase::Playing;
            self.current = Some(track.reference.clone());
            return Some(track);
        }
        self.phase = BgmPhase::Idle;
        self.current = None;
        None
    }

    pub fn has_playable(&self) -> bool {
        self.tracks.iter().any(|track| track.resolved.is_some())
    }

    /// The current track finished; wait the authored delay before the next.
    pub fn on_finished(&mut self) {
        self.phase = BgmPhase::Delay;
        self.timer = self.delay_secs;
        self.entity = None;
        self.current = None;
    }

    /// Tick the inter-track delay. Returns true when the next track may start.
    pub fn tick_delay(&mut self, delta_secs: f32) -> bool {
        if self.phase != BgmPhase::Delay {
            return false;
        }
        self.timer -= delta_secs.max(0.0);
        self.timer <= 0.0
    }
}

pub struct BgmPlugin;

impl Plugin for BgmPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<BgmRequest>()
            .init_resource::<BgmState>()
            .add_systems(Startup, start_configured_bgm)
            .add_systems(Update, (handle_bgm_requests, update_bgm).chain());
    }
}

fn start_configured_bgm(
    config: Option<Res<BgmConfig>>,
    mut state: ResMut<BgmState>,
    mut commands: Commands,
    mut sources: ResMut<Assets<AudioSource>>,
) {
    let Some(config) = config else {
        return;
    };
    if !config.enabled {
        return;
    }
    let loaded = if let Some(map) = config.map.as_deref() {
        load_map_state(&config.client, map)
    } else if let Some(track) = config.menu_track.as_deref() {
        load_track_state(&config.client, track)
    } else {
        Ok(BgmState::default())
    };
    match loaded {
        Ok(mut loaded) => {
            loaded.client = config.client.clone();
            println!(
                "bgm: tracks={} delay={:.3}s gain={:.2} unresolved={}",
                loaded.tracks.len(),
                loaded.delay_secs,
                loaded.gain,
                loaded.unresolved.len()
            );
            *state = loaded;
            start_next(&mut state, &mut commands, &mut sources);
        }
        Err(error) => eprintln!("bgm: {error}"),
    }
}

fn handle_bgm_requests(
    mut requests: MessageReader<BgmRequest>,
    mut state: ResMut<BgmState>,
    mut commands: Commands,
    mut sources: ResMut<Assets<AudioSource>>,
) {
    for request in requests.read() {
        if let Some(entity) = state.entity.take() {
            commands.entity(entity).despawn();
        }
        let loaded = match request {
            BgmRequest::Map(map) => load_map_state(&state.client.clone(), map),
            BgmRequest::Track(track) => load_track_state(&state.client.clone(), track),
            BgmRequest::Stop => Ok(BgmState::default()),
        };
        match loaded {
            Ok(mut loaded) => {
                loaded.client = state.client.clone();
                *state = loaded;
                start_next(&mut state, &mut commands, &mut sources);
            }
            Err(error) => eprintln!("bgm: {error}"),
        }
    }
}

fn update_bgm(
    time: Res<Time>,
    mut state: ResMut<BgmState>,
    mut commands: Commands,
    mut sources: ResMut<Assets<AudioSource>>,
    sinks: Query<&AudioSink>,
) {
    match state.phase {
        BgmPhase::Playing => {
            let Some(entity) = state.entity else {
                return;
            };
            let Ok(sink) = sinks.get(entity) else {
                return;
            };
            if sink.empty() {
                commands.entity(entity).despawn();
                state.on_finished();
            }
        }
        BgmPhase::Delay => {
            if state.tick_delay(time.delta_secs()) {
                start_next(&mut state, &mut commands, &mut sources);
            }
        }
        BgmPhase::Idle => {
            if state.has_playable() {
                start_next(&mut state, &mut commands, &mut sources);
            }
        }
    }
}

fn start_next(
    state: &mut BgmState,
    commands: &mut Commands,
    sources: &mut Assets<AudioSource>,
) {
    let Some(track) = state.next_track() else {
        return;
    };
    let Some(resolved) = track.resolved.as_ref() else {
        return;
    };
    let path = state.client.join("ressound").join(resolved);
    let bytes = match std::fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) => {
            eprintln!("bgm: read {}: {error}", path.display());
            state.on_finished();
            return;
        }
    };
    println!("bgm: playing {} gain={:.2}", track.reference, track.gain);
    let handle = sources.add(AudioSource {
        bytes: Arc::from(bytes.into_boxed_slice()),
    });
    let entity = commands
        .spawn((
            AudioPlayer::new(handle),
            PlaybackSettings::ONCE.with_volume(Volume::Linear(track.gain)),
        ))
        .id();
    state.entity = Some(entity);
}

fn load_map_state(client: &Path, map: &str) -> Result<BgmState, AudioError> {
    let index = SoundIndex::build(&client.join("ressound"))?;
    let playlist = load_bgm_file(&client.join("ressystem"), map, ShnEncoding::Cp949)?
        .ok_or_else(|| AudioError::Io(format!("MapViewInfo has no row for {map}")))?;
    let state = BgmState::from_playlist(&playlist, &index, client.to_path_buf());
    for reference in &state.unresolved {
        eprintln!("bgm: unresolved {reference}");
    }
    Ok(state)
}

fn load_track_state(client: &Path, track: &str) -> Result<BgmState, AudioError> {
    let index = SoundIndex::build(&client.join("ressound"))?;
    let resolved = index
        .resolve(track)
        .ok_or_else(|| AudioError::Io(format!("sound index has no {track}")))?;
    Ok(BgmState::from_track(
        track.to_owned(),
        resolved,
        client.to_path_buf(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use fiesta_shn::{ShnColumn, ShnRow, ShnTable, ShnType, ShnValue};

    fn column(name: &str, code: u32) -> ShnColumn {
        ShnColumn {
            name: name.to_string(),
            code,
            kind: match code {
                9 => ShnType::Str,
                2 => ShnType::U16,
                _ => ShnType::U32,
            },
            length: match code {
                9 => 32,
                _ => 4,
            },
        }
    }

    fn table(b1: &str, b2: &str, b3: &str, delay: u16, volume: u32) -> ShnTable {
        let columns = vec![
            column("ID", 2),
            column("MapName", 9),
            column("BGM_Name_01", 9),
            column("BGM_Name_02", 9),
            column("BGM_Name_03", 9),
            column("BGMDlyTime", 2),
            column("MiniMapScale", 5),
            column("Enlargement", 1),
            column("KingdomMap", 1),
            column("MapFolderName", 9),
            column("MinimapView", 1),
            column("WorldMapView", 1),
            column("Loading", 9),
            column("BGMVol", 3),
        ];
        let row = ShnRow {
            marker: 218,
            values: vec![
                ShnValue::U16(0),
                ShnValue::Str("Adl".to_string()),
                ShnValue::Str(b1.to_string()),
                ShnValue::Str(b2.to_string()),
                ShnValue::Str(b3.to_string()),
                ShnValue::U16(delay),
                ShnValue::F32(1.0),
                ShnValue::U8(1),
                ShnValue::U8(0),
                ShnValue::Str("Adl".to_string()),
                ShnValue::U8(1),
                ShnValue::U8(1),
                ShnValue::Str("-".to_string()),
                ShnValue::U32(volume),
            ],
        };
        ShnTable {
            name: "MapViewInfo".to_string(),
            header: 0,
            record_length: 218,
            encoding: ShnEncoding::Cp949,
            columns,
            rows: vec![row],
            tail: Vec::new(),
        }
    }

    fn temp_sound_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "fiesta-bgm-state-{}-{name}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn authored_row_selects_order_delay_and_gain() {
        let dir = temp_sound_dir("row");
        std::fs::write(dir.join("A.mp3"), b"x").unwrap();
        std::fs::write(dir.join("B.wav"), b"x").unwrap();
        let index = SoundIndex::build(&dir).unwrap();
        let playlist = fiesta_audio::load_bgm(
            "Adl",
            &table("A.mp3", "B.wav", "-", 10_000, 90),
        )
        .unwrap();
        let mut state = BgmState::from_playlist(&playlist, &index, dir.clone());

        assert_eq!(state.delay_secs, 10.0);
        assert!((state.gain - 0.9).abs() < 1e-6);
        let first = state.next_track().expect("first track");
        assert_eq!(first.reference, "A.mp3");
        state.on_finished();
        assert_eq!(state.phase, BgmPhase::Delay);
        assert!(!state.tick_delay(9.0));
        assert!(state.tick_delay(1.5));
        let second = state.next_track().expect("second track");
        assert_eq!(second.reference, "B.wav");
        state.on_finished();
        assert!(state.tick_delay(10.5));
        let wrap = state.next_track().expect("playlist wraps");
        assert_eq!(wrap.reference, "A.mp3");
        let _ = std::fs::remove_dir_all(dir);
    }
}
