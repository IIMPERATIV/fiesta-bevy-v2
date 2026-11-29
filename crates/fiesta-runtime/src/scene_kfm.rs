//! KFM phase and model links for menu scenes (F3.4).
//!
//! The KF file name is the authored link: slot and phase come from its text,
//! never from code arithmetic. No Bevy scene or component lives here.

use std::path::{Path, PathBuf};

use fiesta_nif::{Kfm, KfmAnimation};

/// Phases of `CharSelectAni` (`..._Avatar_<slot>_<phase>.kf`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AvatarPhase {
    Pose,
    ActivePose,
    ActiveEndPose,
    Endtoreturn,
}

/// Phases of `CharCreateAni` (`_Avatar_CreatePose`, `_Avatar_CreateSelect`,
/// idle = `NorStd`/`CobStd`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CreatePhase {
    CreatePose,
    CreateSelect,
    Idle,
}

/// KFM entry by KF file name (substring, case-insensitive). This is the only
/// event-code lookup path: the KF name is the authored link (D0067).
pub fn animation_by_kf_name<'a>(kfm: &'a Kfm, pattern: &str) -> Option<&'a KfmAnimation> {
    let needle = pattern.to_ascii_lowercase();
    kfm.animations
        .iter()
        .find(|animation| animation.kf_file_name.to_ascii_lowercase().contains(&needle))
}

fn avatar_phase_matches(name: &str, phase: AvatarPhase) -> bool {
    let name = name.to_ascii_lowercase();
    match phase {
        AvatarPhase::Endtoreturn => name.contains("endtoreturn"),
        // `ActoiveEndPose` and `ActivePoseEndPose` are shipped spellings.
        AvatarPhase::ActiveEndPose => name.contains("endpose"),
        AvatarPhase::ActivePose => name.contains("activepose") && !name.contains("endpose"),
        AvatarPhase::Pose => {
            name.ends_with("pose.kf") && !name.contains("active") && !name.contains("end")
        }
    }
}

/// Slot/phase -> event code via the KF file names. No code arithmetic.
pub fn avatar_event_code(kfm: &Kfm, slot: usize, phase: AvatarPhase) -> Option<i32> {
    let slot_tag = format!("avatar_{slot}_");
    kfm.animations
        .iter()
        .find(|animation| {
            let name = animation.kf_file_name.to_ascii_lowercase();
            name.contains(&slot_tag) && avatar_phase_matches(&animation.kf_file_name, phase)
        })
        .map(|animation| animation.event_code)
}

/// `CharCreateAni`: phase -> event code via the KF file names.
pub fn create_event_code(kfm: &Kfm, phase: CreatePhase) -> Option<i32> {
    let animation = match phase {
        CreatePhase::CreatePose => animation_by_kf_name(kfm, "createpose"),
        CreatePhase::CreateSelect => animation_by_kf_name(kfm, "createselect"),
        CreatePhase::Idle => animation_by_kf_name(kfm, "norstd")
            .or_else(|| animation_by_kf_name(kfm, "cobstd")),
    }?;
    Some(animation.event_code)
}

/// Model path from the KFM (`nif_file_name`, relative to the KFM folder).
pub fn kfm_model_path(kfm: &Kfm, kfm_dir: &Path) -> PathBuf {
    // Authored KFM paths use Windows separators even on Linux. Normalise
    // before building a Path so `..` components are real parents.
    let authored = kfm.nif_file_name.replace('\\', "/");
    let raw = Path::new(&authored);
    let windows_absolute = authored.as_bytes().get(1) == Some(&b':');
    if raw.is_absolute() || windows_absolute {
        PathBuf::from(&authored)
    } else {
        kfm_dir.join(raw)
    }
}

/// Resting clip for the scene: `Avatar_<slot>_Pose`, else idle, else start.
/// Used as the controller's return target so the authored `Endtoreturn`
/// successor can fire before it loops.
pub fn scene_return_code(kfm: &Kfm, slot: usize) -> i32 {
    if let Some(code) = avatar_event_code(kfm, slot, AvatarPhase::Pose) {
        return code;
    }
    if let Some(animation) = animation_by_kf_name(kfm, "norstd")
        .or_else(|| animation_by_kf_name(kfm, "cobstd"))
    {
        return animation.event_code;
    }
    kfm.animations.first().map(|animation| animation.event_code).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Minimal 2.0.0.0b manifest with the given `(event_code, kf_file_name)`
    /// pairs and no transitions (same byte layout as the parser tests).
    fn kfm_bytes(animations: &[(i32, &str)]) -> Vec<u8> {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(b";Gamebryo KFM File Version 2.0.0.0b\n");
        bytes.push(1);
        for text in ["..\\..\\..\\reschar\\Fighter-m\\set200.nif", "Bip01"] {
            bytes.extend_from_slice(&(text.len() as i32).to_le_bytes());
            bytes.extend_from_slice(text.as_bytes());
        }
        bytes.extend_from_slice(&1i32.to_le_bytes());
        bytes.extend_from_slice(&0i32.to_le_bytes());
        bytes.extend_from_slice(&0.25f32.to_le_bytes());
        bytes.extend_from_slice(&0.1f32.to_le_bytes());
        bytes.extend_from_slice(&(animations.len() as i32).to_le_bytes());
        for (code, kf) in animations {
            bytes.extend_from_slice(&code.to_le_bytes());
            bytes.extend_from_slice(&(kf.len() as i32).to_le_bytes());
            bytes.extend_from_slice(kf.as_bytes());
            bytes.extend_from_slice(&0i32.to_le_bytes());
            bytes.extend_from_slice(&0i32.to_le_bytes());
        }
        bytes.extend_from_slice(&0i32.to_le_bytes());
        bytes
    }

    #[test]
    fn resolves_avatar_slots_and_phases_by_kf_name() {
        let kfm = fiesta_nif::parse_kfm(&kfm_bytes(&[
            (10100010, "Fig-m_Bip01_Avatar_0_Pose.kf"),
            (10101010, "Fig-m_Bip01_Avatar_1_Pose.kf"),
            (10101020, "Fig-m_Bip01_Avatar_1_ActivePose.kf"),
            (10101030, "Fig-m_Bip01_Avatar_1_ActoiveEndPose.kf"),
            (10101031, "Fig-m_Bip01_Avatar_1_ActivePoseEndPose.kf"),
            (1, "Fig-m_Bip01_Avatar_1_Endtoreturn.kf"),
        ]))
        .expect("kfm");
        assert_eq!(avatar_event_code(&kfm, 0, AvatarPhase::Pose), Some(10100010));
        assert_eq!(avatar_event_code(&kfm, 1, AvatarPhase::Pose), Some(10101010));
        assert_eq!(avatar_event_code(&kfm, 3, AvatarPhase::Pose), None);
    }

    #[test]
    fn resolves_create_phases_by_kf_name() {
        let kfm = fiesta_nif::parse_kfm(&kfm_bytes(&[
            (102010, "Fig-m_Bip01_Avatar_CreatePose.kf"),
            (102020, "Fig-m_Bip01_Avatar_CreateSelect.kf"),
            (102030, "Fig-m_NorStd_One_Bip01_NorStd_One.kf"),
        ]))
        .expect("kfm");
        assert_eq!(create_event_code(&kfm, CreatePhase::CreatePose), Some(102010));
        assert_eq!(create_event_code(&kfm, CreatePhase::CreateSelect), Some(102020));
        assert_eq!(create_event_code(&kfm, CreatePhase::Idle), Some(102030));
    }

    #[test]
    fn model_path_follows_the_kfm_reference() {
        let kfm = fiesta_nif::parse_kfm(&kfm_bytes(&[])).expect("kfm");
        let dir = Path::new("C:\\client\\resmenu\\charselect\\CharSelectAni");
        let path = kfm_model_path(&kfm, dir);
        let expected = Path::new("reschar").join("Fighter-m").join("set200.nif");
        assert!(path.ends_with(&expected), "got {}", path.display());
    }
}
