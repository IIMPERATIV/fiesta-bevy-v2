# Camera, lighting and fog semantics (W12b/c)

Read-only audit for `RESEARCH-001` W12b/c. It records the measured rules and
the remaining gaps; it does not implement a runtime slice.

- binary: `Legacy/Fiesta Online 2015/Fiesta Online DE/Fiesta.bin`
- sha256: `0E6BC55E8AE4145BACA49F61888EE4D4FF8CF33DF5E92035DB8FC9950DB7DA3A`
- anchors from `docs/research/binary-evidence.md`, W12 section

## Camera commands

| Command | Anchor / source | Status | Rule |
|---|---|---|---|
| `cSetCameraCtrl` | `crates/fiesta-runtime/src/script_bridge.rs` | implemented | Writes `CameraControl.active`. The authored bool enables or disables script camera control. |
| `cMoveCamera` | `script_bridge.rs` | implemented | Five measured args: map `x`, map `y`, azimuth `angle_xz`, elevation `angle_y`, distance `dist`. It stores a request; the scene consumes it once. |
| `cResetCamera` | `script_bridge.rs` | implemented | Clears `CameraControl` and returns the scene camera to its authored view. |
| `cGetCameraCtrl` | `script_bridge.rs` | query | Returns `CameraControl.active` from the script snapshot. |
| `cCameraEffect` | `0x5490f8` | **not implemented** | Binary-only name; no shipped script chunk calls it. The effect kind, duration and target are unproven. It is a follow-up, not a silent gap. |
| `CameraShake` | `binary-evidence.md` W12 string set | **not implemented** | UI/art names (`CameraShakeNor`, `CameraShaketClick`); no script call site. The trigger is unproven. |
| transition | `script_bridge.rs` | fallback | The `cMoveCamera` transition is a fixed 60-frame value, `FallbackReason::ScriptTransitionDefault`. No authored duration was found. |

## Lighting

| Field | Source | Status | Rule |
|---|---|---|---|
| ambient | `crates/fiesta-runtime/src/scene_light.rs` | implemented | Authored `NiAmbientLight` colour and brightness reach `AmbientLight`. |
| directional | `scene_light.rs` | implemented | Authored colour, dimmer and direction; `LIGHT_LUX_PER_DIMMER = 1000.0` is the measured Blender-exposure calibration (U3). |
| point / spot | `scene_light.rs` | implemented | Colour, dimmer, attenuation terms, cone inner/outer and range are mapped; specular colour and the node mask survive. |
| light controllers | `scene_light.rs`, `map_animation.rs` | implemented | Light colour and dimmer tracks are sampled from the authored controllers. |
| ambient handling | `scene_light.rs` | implemented | Ambient is applied on the scene camera; the authored default is kept when no ambient block exists. |

The 59 `LightAmb*` strings in the binary name UI states, not a second lighting
model. No per-scene light override exists.

## Fog

| Field | Source | Status | Rule |
|---|---|---|---|
| fog flag | `crates/fiesta-runtime/src/render_state.rs` | typed | `RenderState` carries `fog_enabled`, `fog_color` and `fog_depth` from the authored properties. |
| fog colour/depth | `render_state.rs` | **typed gap** | Bevy has no per-material fog colour/depth slot. The values are recorded but not applied by `map_detail.wesl`. |
| `fogon` / `fogoff` | `binary-evidence.md` W12 string set | **not implemented** | The commands have no runtime consumer. Their argument/default is unproven. |
| map fog | `scene_build.rs` | partial | `fog_enabled` defaults to `!sky`; the map slice (`GAME-005`) must apply the authored `GlobalLight`/fog settings. |

## Result

- Camera control and authored lighting are implemented and cited.
- `cCameraEffect` and `CameraShake` are binary/UI-only names with no measured
  runtime behavior; they stay unproven until a call site or capture exists.
- Fog is typed but not applied; `fogon`/`fogoff` and per-material fog colour
  and depth need a runtime task once `GAME-005` composes the first map.
- The follow-up runtime work belongs to `GAME-005` (map fog/light) and a
  camera-effect slice after `GAME-006`; no per-scene override is permitted.
