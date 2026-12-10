//! One authored-shader dispatch boundary (SHADER-009).
//!
//! The registry in [`crate::shader_library`] owns the name-to-role mapping.
//! This module is the only consumer that turns a shape's authored name, its
//! integer extras and its bound shader-map slots into a typed decision.
//! `scene_build` maps the decision to `MapMaterial`; it never compares shader
//! name literals.

use crate::shader_library::{
    lookup, ShaderRole, ShaderStatus, ShaderTarget,
};

/// Shader-map slots referenced by the alpha/vertex-alpha/terrain families.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ShaderSlots {
    pub texture1: u32,
    pub texture2: u32,
    pub alpha: u32,
    pub detail: u32,
}

/// The blend shape selected by an authored material shader.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ShaderBlend {
    #[default]
    None,
    Alpha(ShaderSlots),
    VertexAlpha(ShaderSlots),
    Terrain {
        slots: ShaderSlots,
        no_lighting: bool,
    },
}

/// A stable, typed reason why a shader decision did not reach its full path.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShaderFallback {
    UnknownName,
    MissingExtra { key: &'static str },
    SlotOutOfRange { slot: u32 },
    UnboundSlot { slot: u32 },
}

impl ShaderFallback {
    pub const fn reason(self) -> &'static str {
        match self {
            Self::UnknownName => "SHADER_NAME_UNKNOWN",
            Self::MissingExtra { .. } => "SHADER_SLOT_MISSING",
            Self::SlotOutOfRange { .. } => "SHADER_SLOT_OUT_OF_RANGE",
            Self::UnboundSlot { .. } => "SHADER_SLOT_UNBOUND",
        }
    }
}

/// The complete authored-shader decision for one shape.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShaderDecision {
    /// Exact authored spelling, kept for the trace and the digest.
    pub authored_name: Option<String>,
    pub role: Option<ShaderRole>,
    pub target: ShaderTarget,
    /// `None` only for a name outside the registry.
    pub status: Option<ShaderStatus>,
    pub blend: ShaderBlend,
    pub toon: bool,
    /// Shader-map slot holding the toon ramp when `toon` is set through the
    /// `ToonRampIndex` integer extra (the character/NPC/monster path: the
    /// skinning shader name stays, the extra selects the ramp slot).
    pub toon_ramp_slot: u32,
    /// True only when an authored `ToonRampIndex` extra named the slot;
    /// marker-only toon shapes keep the shared authored ramp fallback.
    pub toon_ramp_indexed: bool,
    pub glass: bool,
    pub line: bool,
    pub fallback: Option<ShaderFallback>,
}

impl ShaderDecision {
    fn standard(authored_name: Option<&str>, fallback: Option<ShaderFallback>) -> Self {
        Self {
            authored_name: authored_name.map(str::to_owned),
            role: None,
            target: ShaderTarget::StandardMaterial,
            status: None,
            blend: ShaderBlend::None,
            toon: false,
            toon_ramp_slot: 0,
            toon_ramp_indexed: false,
            glass: false,
            line: false,
            fallback,
        }
    }

    pub const fn reason(&self) -> Option<&'static str> {
        match self.fallback {
            Some(fallback) => Some(fallback.reason()),
            None => None,
        }
    }
}

/// Resolves the authored name, extras and bound shader-map slots.
///
/// `bound[i]` says whether shader-map slot `i` resolved to an image. Missing
/// or out-of-range extras are typed fallbacks; the corpus census is the
/// evidence that no gate-corpus shape takes those paths. `toon_marker` is the
/// `NsPgToonExtraData` marker, `toon_extra` the measured `NPTR_IS/PTSEV2`
/// shader extra, and a `ToonRampIndex` integer extra selects toon on
/// skinning shapes (characters, NPCs, monsters) with its ramp slot.
pub fn resolve_shader_decision(
    authored_name: Option<&str>,
    extras: &[(String, u32)],
    bound: [bool; 3],
    toon_marker: bool,
    toon_extra: bool,
) -> ShaderDecision {
    let ramp_index = read_extra(extras, "ToonRampIndex");
    let Some(name) = authored_name else {
        if toon_marker || toon_extra || ramp_index.is_some() {
            let mut decision = ShaderDecision {
                authored_name: None,
                role: Some(ShaderRole::Toon),
                target: ShaderTarget::MaterialExtension,
                status: Some(ShaderStatus::Partial),
                blend: ShaderBlend::None,
                toon: true,
                toon_ramp_slot: ramp_index.unwrap_or(0),
                toon_ramp_indexed: ramp_index.is_some(),
                glass: false,
                line: false,
                fallback: None,
            };
            validate_ramp_slot(&mut decision, ramp_index, bound);
            return decision;
        }
        return ShaderDecision::standard(None, None);
    };
    let Some(entry) = lookup(name) else {
        return ShaderDecision::standard(Some(name), Some(ShaderFallback::UnknownName));
    };

    let mut decision = ShaderDecision {
        authored_name: Some(name.to_owned()),
        role: Some(entry.role),
        target: entry.target,
        status: Some(entry.status),
        blend: ShaderBlend::None,
        // Character/NPC/monster shapes keep their skinning shader name and
        // select toon through the `ToonRampIndex` integer extra instead.
        toon: entry.role == ShaderRole::Toon || toon_marker || toon_extra || ramp_index.is_some(),
        toon_ramp_slot: ramp_index.unwrap_or(0),
        toon_ramp_indexed: ramp_index.is_some(),
        glass: entry.role == ShaderRole::Glass,
        line: entry.role == ShaderRole::Line,
        fallback: None,
    };
    validate_ramp_slot(&mut decision, ramp_index, bound);

    match entry.role {
        ShaderRole::AlphaBlend => {
            let (Some(texture1), Some(texture2), Some(alpha)) = (
                read_extra(extras, "Texture1Index"),
                read_extra(extras, "Texture2Index"),
                read_extra(extras, "AlphaBlendMapIndex"),
            ) else {
                decision.fallback = Some(ShaderFallback::MissingExtra {
                    key: "Texture1Index|Texture2Index|AlphaBlendMapIndex",
                });
                return decision;
            };
            let slots = ShaderSlots {
                texture1,
                texture2,
                alpha,
                detail: 0,
            };
            if let Some(slot) = first_out_of_range(&[texture1, texture2, alpha]) {
                decision.fallback = Some(ShaderFallback::SlotOutOfRange { slot });
                return decision;
            }
            if let Some(slot) = first_unbound(&[texture1, texture2, alpha], bound) {
                decision.fallback = Some(ShaderFallback::UnboundSlot { slot });
                return decision;
            }
            decision.blend = ShaderBlend::Alpha(slots);
        }
        ShaderRole::VertexAlphaBlend => {
            let (Some(texture1), Some(texture2), Some(detail)) = (
                read_extra(extras, "Texture1Index"),
                read_extra(extras, "Texture2Index"),
                read_extra(extras, "DetailIndex"),
            ) else {
                decision.fallback = Some(ShaderFallback::MissingExtra {
                    key: "Texture1Index|Texture2Index|DetailIndex",
                });
                return decision;
            };
            let slots = ShaderSlots {
                texture1,
                texture2,
                alpha: 0,
                detail,
            };
            if let Some(slot) = first_out_of_range(&[texture1, texture2, detail]) {
                decision.fallback = Some(ShaderFallback::SlotOutOfRange { slot });
                return decision;
            }
            if let Some(slot) = first_unbound(&[texture1, texture2, detail], bound) {
                decision.fallback = Some(ShaderFallback::UnboundSlot { slot });
                return decision;
            }
            decision.blend = ShaderBlend::VertexAlpha(slots);
        }
        ShaderRole::Terrain => {
            let (Some(texture1), Some(alpha)) = (
                read_extra(extras, "Texture1Index"),
                read_extra(extras, "AlphaBlendMapIndex"),
            ) else {
                decision.fallback = Some(ShaderFallback::MissingExtra {
                    key: "Texture1Index|AlphaBlendMapIndex",
                });
                return decision;
            };
            let slots = ShaderSlots {
                texture1,
                texture2: 0,
                alpha,
                detail: 0,
            };
            let no_lighting = name.eq_ignore_ascii_case("PgTerrain_NL");
            let required: &[u32] = if no_lighting {
                &[texture1]
            } else {
                &[texture1, alpha]
            };
            if let Some(slot) = first_out_of_range(required) {
                decision.fallback = Some(ShaderFallback::SlotOutOfRange { slot });
                return decision;
            }
            if let Some(slot) = first_unbound(required, bound) {
                decision.fallback = Some(ShaderFallback::UnboundSlot { slot });
                return decision;
            }
            decision.blend = ShaderBlend::Terrain { slots, no_lighting };
        }
        _ => {}
    }
    decision
}

/// A `ToonRampIndex` extra must name a bound shader-map slot; an
/// out-of-range or unbound slot is a typed fallback, never slot 0 silently.
fn validate_ramp_slot(decision: &mut ShaderDecision, ramp_index: Option<u32>, bound: [bool; 3]) {
    let Some(slot) = ramp_index else { return };
    if slot > 2 {
        decision.fallback = Some(ShaderFallback::SlotOutOfRange { slot });
    } else if !bound.get(slot as usize).copied().unwrap_or(false) {
        decision.fallback = Some(ShaderFallback::UnboundSlot { slot });
    }
}

fn read_extra(extras: &[(String, u32)], key: &str) -> Option<u32> {
    extras
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case(key))
        .map(|(_, value)| *value)
}

fn first_out_of_range(values: &[u32]) -> Option<u32> {
    values.iter().copied().find(|value| *value > 2)
}

fn first_unbound(values: &[u32], bound: [bool; 3]) -> Option<u32> {
    values
        .iter()
        .copied()
        .find(|value| !bound.get(*value as usize).copied().unwrap_or(false))
}



#[cfg(test)]
mod tests {
    use super::*;
    use crate::shader_library::SHADER_LIBRARY;

    fn make_extras(keys: &[(&str, u32)]) -> Vec<(String, u32)> {
        keys.iter()
            .map(|(key, value)| (key.to_string(), *value))
            .collect()
    }

    #[test]
    fn every_registry_role_resolves_through_the_dispatch() {
        for entry in SHADER_LIBRARY {
            let name = entry.authored_names[0];
            let extras = match entry.role {
                ShaderRole::AlphaBlend => make_extras(&[
                    ("Texture1Index", 0),
                    ("Texture2Index", 1),
                    ("AlphaBlendMapIndex", 2),
                ]),
                ShaderRole::VertexAlphaBlend => make_extras(&[
                    ("Texture1Index", 0),
                    ("Texture2Index", 1),
                    ("DetailIndex", 2),
                ]),
                ShaderRole::Terrain => {
                    make_extras(&[("Texture1Index", 0), ("AlphaBlendMapIndex", 1)])
                }
                _ => Vec::new(),
            };
            let decision = resolve_shader_decision(Some(name), &extras, [true; 3], false, false);
            assert_eq!(decision.role, Some(entry.role), "{name}");
            assert_eq!(decision.target, entry.target, "{name}");
            assert!(decision.fallback.is_none(), "{name}: {:?}", decision.fallback);
            match entry.role {
                ShaderRole::AlphaBlend => assert_eq!(
                    decision.blend,
                    ShaderBlend::Alpha(ShaderSlots {
                        texture1: 0,
                        texture2: 1,
                        alpha: 2,
                        detail: 0
                    })
                ),
                ShaderRole::VertexAlphaBlend => assert_eq!(
                    decision.blend,
                    ShaderBlend::VertexAlpha(ShaderSlots {
                        texture1: 0,
                        texture2: 1,
                        alpha: 0,
                        detail: 2
                    })
                ),
                ShaderRole::Terrain => assert_eq!(
                    decision.blend,
                    ShaderBlend::Terrain {
                        slots: ShaderSlots {
                            texture1: 0,
                            texture2: 0,
                            alpha: 1,
                            detail: 0
                        },
                        no_lighting: name.eq_ignore_ascii_case("PgTerrain_NL")
                    }
                ),
                ShaderRole::Toon => assert!(decision.toon),
                ShaderRole::Line => assert!(decision.line),
                ShaderRole::Glass => assert!(decision.glass),
                _ => {}
            }
        }
    }

    #[test]
    fn missing_out_of_range_unbound_and_unknown_are_typed() {
        let decision =
            resolve_shader_decision(Some("AlphaTextureBlender"), &[], [true; 3], false, false);
        assert_eq!(decision.reason(), Some("SHADER_SLOT_MISSING"));

        let extras = make_extras(&[
            ("Texture1Index", 3),
            ("Texture2Index", 1),
            ("AlphaBlendMapIndex", 2),
        ]);
        let decision =
            resolve_shader_decision(Some("AlphaTextureBlender"), &extras, [true; 3], false, false);
        assert_eq!(decision.reason(), Some("SHADER_SLOT_OUT_OF_RANGE"));

        let extras = make_extras(&[
            ("Texture1Index", 0),
            ("Texture2Index", 1),
            ("AlphaBlendMapIndex", 2),
        ]);
        let decision = resolve_shader_decision(
            Some("AlphaTextureBlender"),
            &extras,
            [true, false, true],
            false,
            false,
        );
        assert_eq!(decision.reason(), Some("SHADER_SLOT_UNBOUND"));

        let decision =
            resolve_shader_decision(Some("NoSuchShader"), &[], [true; 3], false, false);
        assert_eq!(decision.reason(), Some("SHADER_NAME_UNKNOWN"));
    }

    #[test]
    fn toon_ramp_index_selects_toon_on_skinning_shapes() {
        // Character/NPC/monster path: the skinning name stays, the
        // `ToonRampIndex` extra selects toon and names the ramp slot.
        let extras = make_extras(&[("ToonRampIndex", 0)]);
        let decision = resolve_shader_decision(
            Some("FxSkinningBaseMap"),
            &extras,
            [true, false, false],
            false,
            false,
        );
        assert_eq!(decision.role, Some(ShaderRole::Skinning));
        assert!(decision.toon);
        assert!(decision.toon_ramp_indexed);
        assert_eq!(decision.toon_ramp_slot, 0);
        assert!(decision.fallback.is_none(), "{:?}", decision.fallback);

        let unnamed =
            resolve_shader_decision(None, &extras, [true, false, false], false, false);
        assert_eq!(unnamed.role, Some(ShaderRole::Toon));
        assert!(unnamed.toon_ramp_indexed);

        let unbound = resolve_shader_decision(
            Some("FxSkinningBaseMap"),
            &make_extras(&[("ToonRampIndex", 1)]),
            [true, false, false],
            false,
            false,
        );
        assert_eq!(unbound.fallback, Some(ShaderFallback::UnboundSlot { slot: 1 }));

        let out_of_range = resolve_shader_decision(
            Some("FxSkinningBaseMap"),
            &make_extras(&[("ToonRampIndex", 7)]),
            [true; 3],
            false,
            false,
        );
        assert_eq!(
            out_of_range.fallback,
            Some(ShaderFallback::SlotOutOfRange { slot: 7 })
        );
    }

    #[test]
    fn toon_extra_and_marker_select_toon_without_a_name() {
        let marker = resolve_shader_decision(None, &[], [false; 3], true, false);
        assert_eq!(marker.role, Some(ShaderRole::Toon));
        assert!(marker.toon);
        let extra = resolve_shader_decision(None, &[], [false; 3], false, true);
        assert_eq!(extra.role, Some(ShaderRole::Toon));
        assert!(extra.toon);
    }
}
