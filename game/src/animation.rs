//! KFM playback: transitions, blending, combo queues and return-to-stand.
//!
//! A class KFM is a complete N x N transition matrix: every animation has one
//! transition to every other animation (`kind` plus `duration`). `kind == 5`
//! is a hard cut, all other kinds carry a blend duration between 0.05 and 0.3
//! seconds. Text keys on a transition carry Fiesta event codes; they are
//! collected and exposed, but their exact successor semantics is not assumed.
//!
//! Verified on `Fighter-m.kfm`: 212 animations, 44730 transitions, 83 text
//! keys, no self-transitions, every target is a valid animation event code.

use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;

use bevy::ecs::resource::Resource;
use fiesta_nif::Kfm;

use crate::skin::{eval_kf, eval_kf_visibility, load_kf, Kf, Xform};

/// Separate resource so `animate` can borrow the playback state and the
/// scene at the same time.
#[derive(Resource, Default)]
pub struct KfmPlayback {
    pub controller: Option<AnimationController>,
    pub logged: usize,
}

pub type Pose = HashMap<String, Xform>;

/// One row of `ActionViewInfo.shn`: a UI action and the animation codes it
/// maps to. `event_code` is the start animation, `after_code` the hold/return
/// animation (0 when the action has none), `link_index` the paired action.
#[derive(Debug, Clone, Copy, Default)]
pub struct ActionInfo {
    pub event_code: i32,
    pub after_code: i32,
    pub link_index: u16,
}

/// Linear blend of two skeleton poses. Bones missing from one side keep the
/// value of the other side, so a KF that only controls a few bones does not
/// snap the rest of the skeleton.
pub fn blend_pose(from: &Pose, to: &Pose, t: f32) -> Pose {
    let t = t.clamp(0.0, 1.0);
    let mut out = Pose::with_capacity(from.len().max(to.len()));
    for (name, target) in to {
        let mixed = if let Some(start) = from.get(name) {
            Xform {
                translation: start.translation.lerp(target.translation, t),
                rotation: start.rotation.slerp(target.rotation, t),
                scale: start.scale + (target.scale - start.scale) * t,
            }
        } else {
            *target
        };
        out.insert(name.clone(), mixed);
    }
    for (name, start) in from {
        out.entry(name.clone()).or_insert(*start);
    }
    out
}

struct Blend {
    from: Pose,
    elapsed: f32,
    duration: f32,
}

pub struct AnimationController {
    pub kfm: Kfm,
    dir: PathBuf,
    kf: Option<Kf>,
    pub current_code: i32,
    pub time: f32,
    pub duration: f32,
    blend: Option<Blend>,
    queue: VecDeque<i32>,
    pub return_code: i32,
    pub events: Vec<i32>,
    pub log: Vec<String>,
    actions: HashMap<String, ActionInfo>,
    default_return: i32,
    pub current_action: Option<String>,
}

impl AnimationController {
    pub fn new(
        kfm: Kfm,
        dir: PathBuf,
        start_code: i32,
        combo: &[i32],
        return_code: i32,
        actions: HashMap<String, ActionInfo>,
    ) -> Option<Self> {
        let mut controller = Self {
            dir,
            kf: None,
            current_code: start_code,
            time: 0.0,
            duration: 0.01,
            blend: None,
            queue: combo.iter().copied().collect(),
            return_code,
            events: Vec::new(),
            log: Vec::new(),
            actions,
            default_return: return_code,
            current_action: None,
            kfm,
        };
        controller.start(start_code)?;
        Some(controller)
    }

    /// Play a named `ActionViewInfo` action. Prefers the start animation and
    /// falls back to `nAfterCode` when a class KFM does not contain the start
    /// code. Fighter-m has both (801000 = ActSit, 801700 = ActSitKeep).
    pub fn play_action(&mut self, name: &str) -> bool {
        let Some(action) = self
            .actions
            .get(&name.to_ascii_lowercase())
            .copied()
        else {
            self.log.push(format!("action {name}: not in ActionViewInfo"));
            return false;
        };
        let target = if self.kfm.by_event_code(action.event_code).is_some() {
            action.event_code
        } else if action.after_code != 0
            && self.kfm.by_event_code(action.after_code).is_some()
        {
            action.after_code
        } else {
            self.log.push(format!(
                "action {name}: neither {} nor after {} is in the KFM",
                action.event_code, action.after_code
            ));
            return false;
        };
        if !self.transition_to(target) {
            return false;
        }
        self.return_code = if action.after_code != 0 {
            action.after_code
        } else {
            self.default_return
        };
        self.current_action = Some(name.to_string());
        self.log.push(format!(
            "action {name} -> {target} (event {}, after {}, return {})",
            action.event_code, action.after_code, self.return_code
        ));
        true
    }

    fn kf_for(&self, code: i32) -> Option<Kf> {
        let animation = self.kfm.by_event_code(code)?;
        let path = self.dir.join(&animation.kf_file_name);
        let data = std::fs::read(&path).ok()?;
        load_kf(&data)
    }

    fn clip_duration(kf: &Kf) -> f32 {
        (kf.sequence.stop_time - kf.sequence.start_time).max(0.01)
    }

    fn start(&mut self, code: i32) -> Option<()> {
        let kf = self.kf_for(code)?;
        self.duration = Self::clip_duration(&kf);
        self.kf = Some(kf);
        self.current_code = code;
        self.time = 0.0;
        self.blend = None;
        self.log.push(format!("start {code}"));
        Some(())
    }

    /// Pose of the current clip at the current time, before blending.
    fn raw_pose(&self) -> Option<Pose> {
        Some(eval_kf(self.kf.as_ref()?, self.time))
    }

    /// `NiVisController` state of the current clip, by node name.
    pub fn current_visibility(&self) -> Option<HashMap<String, bool>> {
        self.kf
            .as_ref()
            .map(|kf| eval_kf_visibility(kf, self.time))
    }

    /// Switch to another animation using the authored transition rule.
    pub fn transition_to(&mut self, code: i32) -> bool {
        if code == self.current_code || self.kfm.by_event_code(code).is_none() {
            return false;
        }
        let (kind, duration, text_keys) = self
            .kfm
            .by_event_code(self.current_code)
            .and_then(|anim| {
                anim.transitions
                    .iter()
                    .find(|trans| trans.animation == code)
            })
            .map(|trans| {
                (
                    trans.kind,
                    trans.duration.unwrap_or(0.0),
                    trans.text_keys.iter().map(|key| key.event_code).collect(),
                )
            })
            .unwrap_or((5, 0.0, Vec::new()));

        let from_pose = self.raw_pose().unwrap_or_default();
        let next_kf = match self.kf_for(code) {
            Some(kf) => kf,
            None => return false,
        };
        self.duration = Self::clip_duration(&next_kf);
        self.kf = Some(next_kf);
        let previous = self.current_code;
        self.current_code = code;
        self.time = 0.0;
        // Sub-millisecond durations are effectively a hard cut; keeping them
        // as a blend would only produce a misleading "blend done" line.
        self.blend = if kind == 5 || duration < 0.001 {
            None
        } else {
            Some(Blend {
                from: from_pose,
                elapsed: 0.0,
                duration,
            })
        };
        for key in &text_keys {
            self.events.push(*key);
        }
        self.log.push(format!(
            "{previous} -> {code}: kind={kind} blend={:.3}s keys={text_keys:?} queued={}",
            if self.blend.is_some() { duration } else { 0.0 },
            self.queue.len()
        ));
        true
    }

    /// Advance the clip. Returns the pose to apply to the skeleton, or `None`
    /// if playback is idle.
    pub fn update(&mut self, dt: f32) -> Option<Pose> {
        self.time += dt;
        if self.time >= self.duration {
            self.finish();
        }
        let mut pose = self.raw_pose()?;
        if let Some(blend) = &mut self.blend {
            blend.elapsed += dt;
            if blend.elapsed >= blend.duration {
                self.log.push(format!("blend done {:.3}s", blend.duration));
                self.blend = None;
            } else {
                let t = blend.elapsed / blend.duration;
                pose = blend_pose(&blend.from, &pose, t);
            }
        }
        Some(pose)
    }

    /// End of clip. Priority: queued combo stage, hold/return loop, text-key
    /// successor, return to stand.
    ///
    /// The return loop comes before the text key on purpose. Hold animations
    /// such as `ActSitKeep` (801700) carry a text key to `ActStand` for the
    /// case where something transitions away from them; while they are the
    /// current return target they must loop instead of standing up.
    fn finish(&mut self) {
        if let Some(code) = self.queue.pop_front() {
            if self.transition_to(code) {
                return;
            }
        }
        if self.current_code == self.return_code {
            self.time = 0.0;
            return;
        }
        let text_key = self.kfm.by_event_code(self.current_code).and_then(|anim| {
            anim.transitions
                .iter()
                .flat_map(|trans| &trans.text_keys)
                .map(|key| key.event_code)
                .find(|code| self.kfm.by_event_code(*code).is_some())
        });
        if let Some(code) = text_key {
            if self.transition_to(code) {
                return;
            }
        }
        if self.kfm.by_event_code(self.return_code).is_some() {
            let _ = self.transition_to(self.return_code);
        }
        self.time = 0.0;
    }

}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::math::{Quat, Vec3};

    fn pose(translation: Vec3, rotation: Quat) -> Pose {
        let mut p = Pose::new();
        p.insert(
            "Bip01 Spine".to_string(),
            Xform {
                translation,
                rotation,
                scale: 1.0,
            },
        );
        p
    }

    #[test]
    fn blends_translation_rotation_and_scale() {
        let a = pose(Vec3::ZERO, Quat::IDENTITY);
        let mut b = pose(Vec3::new(10.0, 0.0, 0.0), Quat::from_rotation_y(1.0));
        b.get_mut("Bip01 Spine").unwrap().scale = 2.0;
        let mid = blend_pose(&a, &b, 0.5);
        let x = mid["Bip01 Spine"];
        assert!((x.translation.x - 5.0).abs() < 1e-5);
        assert!((x.scale - 1.5).abs() < 1e-5);
        assert_ne!(x.rotation, Quat::IDENTITY);
        assert_eq!(blend_pose(&a, &b, 1.0)["Bip01 Spine"].translation.x, 10.0);
    }

    #[test]
    fn keeps_bones_present_on_only_one_side() {
        let mut a = pose(Vec3::ZERO, Quat::IDENTITY);
        a.insert(
            "Bip01 Head".to_string(),
            Xform {
                translation: Vec3::new(1.0, 2.0, 3.0),
                ..Default::default()
            },
        );
        let mut b = pose(Vec3::X, Quat::IDENTITY);
        b.insert(
            "Bip01 Foot".to_string(),
            Xform {
                translation: Vec3::Y,
                ..Default::default()
            },
        );
        let mixed = blend_pose(&a, &b, 0.5);
        assert_eq!(mixed.len(), 3);
        assert_eq!(mixed["Bip01 Head"].translation, Vec3::new(1.0, 2.0, 3.0));
        assert_eq!(mixed["Bip01 Foot"].translation, Vec3::Y);
    }

    #[test]
    fn clamps_blend_factor() {
        let a = pose(Vec3::ZERO, Quat::IDENTITY);
        let b = pose(Vec3::X, Quat::IDENTITY);
        assert_eq!(blend_pose(&a, &b, -1.0)["Bip01 Spine"].translation, Vec3::ZERO);
        assert_eq!(blend_pose(&a, &b, 2.0)["Bip01 Spine"].translation, Vec3::X);
    }
}
