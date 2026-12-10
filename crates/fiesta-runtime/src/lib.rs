//! Bevy runtime layer for the Fiesta port (F3).
//!
//! Layer L3 owns Bevy resources, components, materials, plugins and the
//! authoritative file loading. Format parsing stays in `fiesta-nif` and
//! authored data links arrive through `fiesta-links`.

pub mod animation;
pub mod bgm;
pub mod bspline;
pub mod collision;
pub mod frame;
pub mod map_animation;
pub mod map_scene;
pub mod material;
pub mod mesh;
pub mod nif_extras;
pub mod nif_loader;
pub mod nif_particles;
pub mod nif_query;
pub mod outline;
pub mod particle_sim;
pub mod path;
pub mod post_process;
pub mod render_state;
pub mod scene_args;
pub mod scene_build;
pub mod shader_dispatch;
pub mod shader_library;
pub mod scene_camera;
pub mod scene_events;
pub mod scene_light;
pub mod scene_graph;
pub mod screen_effect;
pub mod script_bridge;
pub mod sfx;
pub mod skin;
pub mod texture;
pub mod texture_effect;

use bevy::prelude::*;

pub use bgm::{BgmConfig, BgmPhase, BgmPlugin, BgmRequest, BgmState};
pub use frame::{
    GbMat3, GbQuat, GbTransform, GbVec3, camera_forward, euler_zxy,
    euler_zxy_to_authored, look_at_basis, quat_from_basis, rot_z_up, rot_z_up_mat3,
    rot_z_up_mat4,
};
pub use map_scene::{animate_map_objects, transform_from_matrix};
pub use mesh::{MeshBuilder, make_mesh};
pub use scene_camera::{CameraSample, SceneCamera};
pub use scene_events::AccountReady;
pub use sfx::{SfxConfig, SfxPlugin, SfxRequest, SfxState, UI_CLICK_FILE};
pub use scene_light::{LIGHT_LUX_PER_DIMMER, SceneLight, authored_lights};
pub use nif_loader::{
    LoadError, NifLoader, read_kfm, read_nif, resolve_client_path_roots, try_read_kfm,
    try_read_nif,
};
pub use material::{FiestaMaterialPlugin, MAP_DETAIL_SHADER, MapDetail, MapDetailParams, MapMaterial};
pub use outline::{
    OUTLINE_COLOR, OUTLINE_SCENE_WIDTH, OUTLINE_SHADER, OUTLINE_WIDTH, OutlineMaterial,
    OutlineParams, OutlinePlugin, scene_outline_material,
};
pub use post_process::{
    BLOOM_INTENSITY, BLOOM_RADIUS, BLOOM_SOFT_KNEE, BLOOM_THRESHOLD, FILM_GRAIN_INTENSITY,
    FILM_GRAIN_SHADER, FILM_GRAIN_SIZE, FILM_GRAIN_SPEED, FilmGrain, FilmGrainPlugin, OutlineMode,
    PostMode, SCENE_BLOOM_SHADER, SceneBloom, SceneBloomPlugin, ScenePostProcess,
    ScenePostProcessPlugin,
};
pub use shader_dispatch::{
    resolve_shader_decision, ShaderBlend, ShaderDecision, ShaderFallback, ShaderSlots,
};
pub use shader_library::{
    SHADER_FILES, SHADER_LIBRARY, ShaderEntry, ShaderFile, ShaderFileKind, ShaderGap, ShaderRole,
    ShaderStatus, ShaderTarget, lookup as lookup_shader,
};
pub use scene_args::SceneArgs;
pub use screen_effect::{
    SCREEN_EFFECT_AMOUNT, SCREEN_EFFECT_INTENSITY, SCREEN_EFFECT_SHADER, SCREEN_EFFECT_THRESHOLD,
    SCREEN_EFFECT_TINT, SCREEN_GLOW, SCREEN_GRAYSCALE, SCREEN_SPECTRAL_GLOW, ScreenEffect,
    ScreenEffectPlugin,
};
pub use scene_graph::{
    av_matrix, build_node_animation, build_node_graph, collect_node_graph, node_parts,
    sane_interpolator_rotation, sane_interpolator_scale, sane_interpolator_translation,
};
pub use script_bridge::{
    CallOutcome, CameraControl, CameraMove, EventHost, LockId, MenuId, PlayerMotion,
    SCRIPT_BLINK_HALF_PERIOD, ScriptBridgePlugin, ScriptCamera, ScriptConfig, ScriptRequests,
    ScriptRunner, ScriptWindow, ScriptWorld, WindowId, WindowState, prime_tutorial,
};
pub use map_animation::{
    accumulate_transform, blend_bool, blend_float, blend_transform, normalized_blend_weights,
    BlendTransform, FloatTrack, MapAlphaAnimation, MapAnimations, MapFlipAnimation, MapMorph,
    MapNodeInstance, MapUvAnimation, NodeAnimation, NodeGraph, NodeTrack, SequenceClip,
    SequenceFade, SequenceManager, SequencePlayback, SequenceTextEvent, SkinnedInstancePart,
    block_ref, cycle_controller_time, wrap_controller_time,
};

/// All Bevy-side pieces that the game app installs. More plugins move here in
/// later F3 slices; the game keeps only app setup and gameplay systems.
pub struct FiestaRuntimePlugin;

impl Plugin for FiestaRuntimePlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            FiestaMaterialPlugin,
            OutlinePlugin,
            ScreenEffectPlugin,
            ScriptBridgePlugin,
            BgmPlugin,
        ));
    }
}
