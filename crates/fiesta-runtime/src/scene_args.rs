//! Scene arguments shared by the runtime systems (F3.5).

use std::collections::HashSet;
use std::path::PathBuf;

use bevy::ecs::resource::Resource;
use bevy::math::Vec3;

#[derive(Resource, Default)]
pub struct SceneArgs {
    pub nif: PathBuf,
    pub client: PathBuf,
    /// `--class` selector for the map actor. `None` defaults to `Fighter-m`
    /// (M4.4; runtime class switching is out of scope).
    pub class: Option<String>,
    pub kf: Option<PathBuf>,
    pub kfm: Option<PathBuf>,
    pub shn_spawn: bool,
    pub action: Option<String>,
    pub event_code: Option<i32>,
    pub combo: Vec<i32>,
    pub return_code: i32,
    pub head: Option<PathBuf>,
    pub hair: Option<PathBuf>,
    pub map: Option<PathBuf>,
    pub time: f32,
    pub play: bool,
    pub solid: bool,
    pub demo: bool,
    pub debug: bool,
    pub free: bool,
    pub focus_head: bool,
    pub rig_set: Option<PathBuf>,
    pub orbit_yaw: f32,
    pub no_sky: bool,
    pub no_water: bool,
    pub no_props: bool,
    pub no_audio: bool,
    pub map_time: Option<f32>,
    pub lit: bool,
    pub terrain_rotate_180: bool,
    pub sky_scale: Option<f32>,
    pub prefer_client: HashSet<String>,
    pub camera_distance: Option<f32>,
    pub capture_frame: Option<u32>,
    pub exit_frame: Option<u32>,
    pub toggle_sex_frame: Option<u32>,
    /// Test hook: from this frame on, `player_move` treats KeyW as pressed.
    /// Headless walk-pose and facing capture (M4.4).
    pub player_walk_frame: Option<u32>,
    pub screenshot: String,
    pub fog_scale: f32,
    pub shadows: bool,
    pub sun: Vec3,
    pub target: Option<Vec3>,
    pub eye: Option<Vec3>,
}
