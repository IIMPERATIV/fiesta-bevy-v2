//! Bevy side of the S2 script bridge (F4/S3).
//!
//! The pure `fiesta-script` crate decodes the shipped Lua chunks and emits
//! typed `EngineCall`s. Here they become Bevy resources and camera effects.
//! Nothing changes unless a script actually emits an event, so every existing
//! headless capture stays byte-for-byte stable without `--script`.

use std::collections::BTreeSet;
use std::path::PathBuf;

use bevy::prelude::*;
use fiesta_script::{
    EngineCall, ScriptError, ScriptHost, ScriptRegistry, Value, Vm,
};

/// Marker for the camera a running script is allowed to move.
#[derive(Component, Debug, Default)]
pub struct ScriptCamera;

#[derive(Message, Debug, Clone)]
pub struct ScriptEvent(pub EngineCall);

#[derive(Resource, Debug, Default)]
pub struct CameraControl {
    pub active: bool,
    pub target: Option<Vec3>,
    pub transition_frames: u32,
}

#[derive(Resource, Debug, Default)]
pub struct WindowState {
    pub open: BTreeSet<String>,
    pub blinking: BTreeSet<String>,
    pub input_enabled: bool,
}

#[derive(Clone, Debug, Default)]
pub struct EventHost {
    pub calls: Vec<EngineCall>,
}

impl ScriptHost for EventHost {
    fn call(&mut self, call: EngineCall) -> Result<Value, ScriptError> {
        self.calls.push(call);
        Ok(Value::from(0.0))
    }
}

#[derive(Resource, Clone, Debug)]
pub struct ScriptConfig {
    pub enabled: bool,
    pub client: PathBuf,
    pub module: String,
}

#[derive(Resource, Default)]
pub struct ScriptRunner {
    vm: Option<Vm<EventHost>>,
}

impl ScriptRunner {
    pub fn load(&mut self, client: PathBuf, module: &str) -> Result<(), ScriptError> {
        let registry = ScriptRegistry::from_client(client)?;
        let chunk = registry
            .get(module)
            .cloned()
            .ok_or_else(|| ScriptError::MissingModule(module.to_owned()))?;
        let mut vm = Vm::with_registry(&chunk, EventHost::default(), registry);
        vm.run_root()?;
        self.vm = Some(vm);
        Ok(())
    }

    pub fn call(&mut self, name: &str, args: Vec<Value>) -> Result<Vec<Value>, ScriptError> {
        let vm = self
            .vm
            .as_mut()
            .ok_or_else(|| ScriptError::MissingModule("script runner".to_owned()))?;
        vm.call_global(name, args)
    }

    pub fn take_calls(&mut self) -> Vec<EngineCall> {
        match self.vm.as_mut() {
            Some(vm) => std::mem::take(&mut vm.host_mut().calls),
            None => Vec::new(),
        }
    }

    pub fn is_running(&self) -> bool {
        self.vm.is_some()
    }
}

pub struct ScriptBridgePlugin;

impl Plugin for ScriptBridgePlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<ScriptEvent>()
            .init_resource::<CameraControl>()
            .init_resource::<WindowState>()
            .init_resource::<ScriptRunner>()
            .add_systems(Update, apply_script_events)
            .add_systems(PostUpdate, apply_camera_control);
    }
}

fn apply_engine_call(call: &EngineCall, camera: &mut CameraControl, window: &mut WindowState) {
    let name = call.function.as_str();
    match name {
        "cMoveCamera" => {
            let x = call.arg_number(0).unwrap_or(0.0) as f32;
            let y = call.arg_number(1).unwrap_or(0.0) as f32;
            let z = call.arg_number(2).unwrap_or(0.0) as f32;
            camera.target = Some(Vec3::new(x, y, z));
            camera.active = true;
            camera.transition_frames = call.arg_number(3).unwrap_or(60.0) as u32;
        }
        "cResetCamera" => {
            camera.active = false;
            camera.target = None;
            camera.transition_frames = 0;
        }
        "cSetCameraCtrl" => camera.active = call.arg_bool(0).unwrap_or(true),
        "cSetEnableInput" => window.input_enabled = call.arg_bool(0).unwrap_or(true),
        _ if name.starts_with("cSetOpen") => {
            let window_name = name.trim_start_matches("cSetOpen");
            if call.arg_bool(0).unwrap_or(true) {
                window.open.insert(window_name.to_owned());
            } else {
                window.open.remove(window_name);
            }
        }
        _ if name.starts_with("cShow") && name.ends_with("Win") => {
            window.open.insert(name.to_owned());
        }
        _ if name.starts_with("cClose") => {
            window.open.remove(name.trim_start_matches("cClose"));
        }
        _ if name.starts_with("cRemoveBlink") => {
            window.blinking.remove(name.trim_start_matches("cRemoveBlink"));
        }
        _ if name.starts_with("cBlink") => {
            window.blinking.insert(name.trim_start_matches("cBlink").to_owned());
        }
        _ => {}
    }
}

fn apply_script_events(
    mut messages: MessageReader<ScriptEvent>,
    mut camera: ResMut<CameraControl>,
    mut window: ResMut<WindowState>,
) {
    for message in messages.read() {
        apply_engine_call(&message.0, &mut camera, &mut window);
    }
}

fn apply_camera_control(
    mut camera: ResMut<CameraControl>,
    mut cameras: Query<&mut Transform, With<ScriptCamera>>,
) {
    if !camera.active {
        return;
    }
    if let Some(target) = camera.target {
        for transform in &mut cameras {
            let _ = transform.looking_at(target, Vec3::Y);
        }
    }
    camera.transition_frames = camera.transition_frames.saturating_sub(1);
    if camera.transition_frames == 0 {
        camera.active = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fiesta_script::EngineFn;

    fn call(name: &str, args: Vec<Value>) -> EngineCall {
        EngineCall::new(EngineFn::from_name(name).expect("measured name"), args)
    }

    #[test]
    fn typed_calls_drive_camera_and_window_state() {
        let mut camera = CameraControl::default();
        let mut window = WindowState::default();

        apply_engine_call(
            &call("cMoveCamera", vec![Value::from(1.0), Value::from(2.0), Value::from(3.0), Value::from(10.0)]),
            &mut camera,
            &mut window,
        );
        assert!(camera.active);
        assert_eq!(camera.target, Some(Vec3::new(1.0, 2.0, 3.0)));
        assert_eq!(camera.transition_frames, 10);

        apply_engine_call(
            &call("cSetOpenInvenWin", vec![Value::Bool(true)]),
            &mut camera,
            &mut window,
        );
        assert!(window.open.contains("InvenWin"));
        apply_engine_call(&call("cBlinkMainMenu", vec![Value::Bool(true)]), &mut camera, &mut window);
        assert!(window.blinking.contains("MainMenu"));
        apply_engine_call(&call("cRemoveBlinkMainMenu", vec![]), &mut camera, &mut window);
        assert!(!window.blinking.contains("MainMenu"));

        apply_engine_call(&call("cResetCamera", vec![]), &mut camera, &mut window);
        assert!(!camera.active);
        assert!(camera.target.is_none());
    }

    #[test]
    fn runner_loads_installed_script_and_emits_calls() {
        let Ok(value) = std::env::var("FIESTA_CLIENT_DIR") else {
            eprintln!("FIESTA_CLIENT_DIR unset: skipping runner test");
            return;
        };
        let mut runner = ScriptRunner::default();
        runner
            .load(std::path::PathBuf::from(value), "Tutorial")
            .expect("Tutorial module loads from client root");
        for entry in ["Init", "Main"] {
            runner.call(entry, Vec::new()).unwrap_or_else(|e| panic!("{entry}: {e}"));
        }
        assert!(runner.is_running());
        assert!(!runner.take_calls().is_empty());
    }
}
