//! Authored render state from `NiZBufferProperty`, `NiStencilProperty`,
//! `NiDitherProperty`, `NiFogProperty`, `NiSpecularProperty` and
//! `NiShadeProperty`.
//!
//! Bevy exposes depth/stencil/blend through the material pipeline descriptor
//! and specular/flat/dither through the Fiesta shader. Stencil reference and
//! per-material fog colour/depth have no Bevy material slot; they stay in the
//! typed state and are recorded as explicit gaps in the audit.

use std::fmt::Write as _;

use bevy::render::render_resource::{
    BlendComponent, BlendFactor, BlendOperation, BlendState, CompareFunction, Face,
    RenderPipelineDescriptor, StencilFaceState, StencilOperation, StencilState,
};
use fiesta_nif::{Alpha, Block, Dither, Fog, Nif, Shade, Specular, Stencil, ZBuffer};

use crate::map_animation::block_ref;

/// `NiZBufferProperty`: bit 0 test, bit 1 write, `function` raw `TestFunction`.
#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub struct DepthState {
    pub test: bool,
    pub write: bool,
    pub function: u32,
}

/// `NiStencilProperty` fields, kept raw so the same state can be tested and
/// logged. `reference` is a render-pass value in wgpu and is not part of the
/// pipeline descriptor.
#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub struct StencilStateRaw {
    pub enabled: bool,
    pub function: u32,
    pub reference: u32,
    pub mask: u32,
    pub fail_action: u32,
    pub z_fail_action: u32,
    pub pass_action: u32,
    pub draw_mode: u32,
}

/// `NiVertexColorProperty`: authored vertex-colour mode, lighting mode and
/// flags. `vertex_mode == 0` ignores the mesh colours; `lighting_mode == 0`
/// is emissive (unlit) and is applied as `unlit` in `scene_build`.
#[derive(Clone, Copy, Debug, Default, Hash, PartialEq, Eq)]
pub struct VertexColorState {
    pub flags: u16,
    pub vertex_mode: u32,
    pub lighting_mode: u32,
}

/// `NiAlphaProperty` test function and reference, applied in
/// `map_detail.wesl` after the authored texture composition.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AlphaTestState {
    pub function: u32,
    pub reference: f32,
}

/// Render state consumed by `MapDetail::specialize` and `map_detail.wesl`.
#[derive(Clone, Debug)]
pub struct RenderState {
    pub depth: Option<DepthState>,
    pub stencil: Option<StencilStateRaw>,
    /// `NiVertexColorProperty`, kept typed even when the material path only
    /// applies part of it.
    pub vertex_color: Option<VertexColorState>,
    /// Exact authored alpha blend factors when the alpha property enables
    /// blending and both factors are known.
    pub alpha_blend: Option<BlendState>,
    /// An authored blend factor outside the D3D 0..10 set; kept visible.
    pub alpha_blend_gap: bool,
    /// Authored alpha test, including the reference threshold.
    pub alpha_test: Option<AlphaTestState>,
    pub dither: bool,
    /// `NiShadeProperty` bit 0 clear means hard/flat shading.
    pub flat_shading: bool,
    pub specular_enabled: bool,
    pub fog_enabled: Option<bool>,
    /// Kept for the audit; Bevy has no per-material fog colour/depth slot.
    pub fog_color: Option<[f32; 3]>,
    pub fog_depth: Option<f32>,
}

impl Default for RenderState {
    fn default() -> Self {
        Self {
            depth: None,
            stencil: None,
            vertex_color: None,
            alpha_blend: None,
            alpha_blend_gap: false,
            alpha_test: None,
            dither: false,
            flat_shading: false,
            // Gamebryo defaults to specular enabled when no NiSpecularProperty
            // overrides it.
            specular_enabled: true,
            fog_enabled: None,
            fog_color: None,
            fog_depth: None,
        }
    }
}

impl RenderState {
    pub fn from_properties(nif: &Nif, properties: &[i32]) -> Self {
        let mut zbuffer = None;
        let mut stencil = None;
        let mut dither = None;
        let mut fog = None;
        let mut specular = None;
        let mut shade = None;
        let mut alpha = None;
        let mut vertex_color = None;
        for &property in properties {
            match block_ref(nif, property) {
                Some(Block::ZBuffer(value)) => zbuffer = Some(value),
                Some(Block::Stencil(value)) => stencil = Some(value),
                Some(Block::Dither(value)) => dither = Some(value),
                Some(Block::Fog(value)) => fog = Some(value),
                Some(Block::Specular(value)) => specular = Some(value),
                Some(Block::Shade(value)) => shade = Some(value),
                Some(Block::Alpha(value)) => alpha = Some(value),
                Some(Block::VertexColor(value)) => vertex_color = Some(value),
                _ => {}
            }
        }
        let mut state = Self::from_blocks(zbuffer, stencil, dither, fog, specular, shade, alpha);
        state.vertex_color = vertex_color.map(|value| VertexColorState {
            flags: value.flags,
            vertex_mode: value.vertex_mode,
            lighting_mode: value.lighting_mode,
        });
        state
    }

    #[allow(clippy::too_many_arguments)]
    pub fn from_blocks(
        zbuffer: Option<&ZBuffer>,
        stencil: Option<&Stencil>,
        dither: Option<&Dither>,
        fog: Option<&Fog>,
        specular: Option<&Specular>,
        shade: Option<&Shade>,
        alpha: Option<&Alpha>,
    ) -> Self {
        let mut state = Self::default();
        if let Some(zbuffer) = zbuffer {
            state.depth = Some(DepthState {
                test: zbuffer.flags & 0x0001 != 0,
                write: zbuffer.flags & 0x0002 != 0,
                function: zbuffer.function,
            });
        }
        if let Some(stencil) = stencil {
            state.stencil = Some(StencilStateRaw {
                enabled: stencil.enabled != 0,
                function: stencil.function,
                reference: stencil.reference,
                mask: stencil.mask,
                fail_action: stencil.fail_action,
                z_fail_action: stencil.z_fail_action,
                pass_action: stencil.pass_action,
                draw_mode: stencil.draw_mode,
            });
        }
        if let Some(dither) = dither {
            state.dither = dither.flags & 0x0001 != 0;
        }
        if let Some(fog) = fog {
            state.fog_enabled = Some(fog.flags & 0x0001 != 0);
            state.fog_color = Some([fog.color.r, fog.color.g, fog.color.b]);
            state.fog_depth = Some(fog.depth);
        }
        if let Some(specular) = specular {
            state.specular_enabled = specular.flags & 0x0001 != 0;
        }
        if let Some(shade) = shade {
            // ShadeFlags: 0 = SHADING_HARD, 1 = SHADING_SMOOTH.
            state.flat_shading = shade.flags & 0x0001 == 0;
        }
        if let Some(alpha) = alpha {
            state.apply_alpha(alpha);
        }
        state
    }

    fn apply_alpha(&mut self, alpha: &Alpha) {
        // `AlphaFlags` bitfield: blend bit 0, source bits 1..4, destination
        // bits 5..8, alpha test bit 9, test function bits 10..12.
        if alpha.flags & 0x0001 != 0 {
            let src = ((alpha.flags >> 1) & 0x000F) as u32;
            let dst = ((alpha.flags >> 5) & 0x000F) as u32;
            if let (Some(src_factor), Some(dst_factor)) =
                (blend_factor(src), blend_factor(dst))
            {
                let component = BlendComponent {
                    src_factor,
                    dst_factor,
                    operation: BlendOperation::Add,
                };
                self.alpha_blend = Some(BlendState {
                    color: component,
                    alpha: component,
                });
            } else {
                self.alpha_blend_gap = true;
            }
        }
        if alpha.flags & 0x0200 != 0 {
            self.alpha_test = Some(AlphaTestState {
                function: ((alpha.flags >> 10) & 0x0007) as u32,
                reference: alpha.threshold as f32 / 255.0,
            });
        }
    }

    /// StandardMaterial mode used with the authored pipeline blend. The
    /// authored test function is applied in `map_detail.wesl`; Bevy's Mask
    /// mode only implements a greater-equal cutoff.
    pub fn alpha_mode(&self) -> bevy::prelude::AlphaMode {
        if self.alpha_blend.is_some() || self.alpha_blend_gap {
            bevy::prelude::AlphaMode::Blend
        } else {
            bevy::prelude::AlphaMode::Opaque
        }
    }

    /// Bits consumed by `map_detail.wesl`.
    pub fn shader_flags(&self) -> u32 {
        let mut flags = 0u32;
        if self.specular_enabled {
            flags |= 1;
        }
        if self.flat_shading {
            flags |= 2;
        }
        if self.dither {
            flags |= 4;
        }
        flags
    }

    pub fn key(&self) -> RenderStateKey {
        RenderStateKey {
            depth: self.depth,
            stencil: self.stencil,
            alpha_blend: self.alpha_blend,
            cull_mode: self.cull_mode(),
        }
    }

    pub fn cull_mode(&self) -> Option<Option<Face>> {
        let stencil = self.stencil?;
        match stencil.draw_mode {
            // DRAW_CCW: standard back-face culling.
            1 => Some(Some(Face::Back)),
            // DRAW_CW: effectively flip the faces.
            2 => Some(Some(Face::Front)),
            // DRAW_BOTH: double-sided.
            3 => Some(None),
            // DRAW_CCW_OR_BOTH is the application default; leave the
            // material's existing cull mode alone.
            _ => None,
        }
    }

    /// Applies the fields Bevy exposes on the material pipeline. Unknown
    /// authored values are ignored here and stay visible in the audit note.
    /// Authored depth/stencil/vertex-colour state as applied to the pipeline.
    /// Used by `NIF_TRACE_RENDER_STATE` and by the render-state tests.
    pub fn trace(&self, name: &str) -> String {
        let mut out = String::new();
        let _ = write!(out, "render_state {name}:");
        match self.depth {
            Some(depth) => {
                let compare = if depth.test {
                    zbuffer_compare(depth.function)
                } else {
                    CompareFunction::Always
                };
                let _ = write!(
                    out,
                    " depth test={} write={} function={} compare={compare:?}",
                    depth.test, depth.write, depth.function
                );
            }
            None => {
                let _ = write!(out, " depth -");
            }
        }
        match self.stencil {
            Some(stencil) => {
                let _ = write!(
                    out,
                    " stencil enabled={} function={} reference={} mask={:#x} fail={} zfail={} pass={} draw={}",
                    stencil.enabled,
                    stencil.function,
                    stencil.reference,
                    stencil.mask,
                    stencil.fail_action,
                    stencil.z_fail_action,
                    stencil.pass_action,
                    stencil.draw_mode
                );
            }
            None => {
                let _ = write!(out, " stencil -");
            }
        }
        match self.vertex_color {
            Some(vertex) => {
                let _ = write!(
                    out,
                    " vertex mode={} lighting={} flags={:#x} unlit={}",
                    vertex.vertex_mode,
                    vertex.lighting_mode,
                    vertex.flags,
                    vertex.lighting_mode == 0
                );
            }
            None => {
                let _ = write!(out, " vertex -");
            }
        }
        match self.alpha_test {
            Some(test) => {
                let _ = write!(
                    out,
                    " alpha_test function={} reference={:.3}",
                    test.function, test.reference
                );
            }
            None => {
                let _ = write!(out, " alpha_test -");
            }
        }
        match self.alpha_blend {
            Some(blend) => {
                let _ = write!(
                    out,
                    " alpha_blend src={:?} dst={:?} op={:?}",
                    blend.color.src_factor, blend.color.dst_factor, blend.color.operation
                );
            }
            None => {
                let _ = write!(out, " alpha_blend -");
            }
        }
        if self.alpha_blend_gap {
            let _ = write!(out, " alpha_blend_gap");
        }
        let _ = write!(
            out,
            " dither={} flat={} specular={} fog={:?} fog_color={:?} fog_depth={:?} shader_flags={:#x}",
            self.dither,
            self.flat_shading,
            self.specular_enabled,
            self.fog_enabled,
            self.fog_color,
            self.fog_depth,
            self.shader_flags()
        );
        out
    }

    pub fn apply(&self, descriptor: &mut RenderPipelineDescriptor) {
        self.key().apply(descriptor);
    }
}

/// Hashable pipeline permutation key for `MapDetail`'s `AsBindGroup` data.
#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub struct RenderStateKey {
    pub depth: Option<DepthState>,
    pub stencil: Option<StencilStateRaw>,
    pub alpha_blend: Option<BlendState>,
    pub cull_mode: Option<Option<Face>>,
}

impl RenderStateKey {
    pub fn apply(&self, descriptor: &mut RenderPipelineDescriptor) {
        if let Some(depth) = self.depth {
            if let Some(depth_stencil) = descriptor.depth_stencil.as_mut() {
                depth_stencil.depth_write_enabled = Some(depth.write);
                depth_stencil.depth_compare = Some(if depth.test {
                    zbuffer_compare(depth.function)
                } else {
                    CompareFunction::Always
                });
            }
        }
        if let Some(stencil) = self.stencil {
            if let Some(depth_stencil) = descriptor.depth_stencil.as_mut() {
                // Bevy's 3D pass uses Depth32Float, which has no stencil
                // aspect. wgpu rejects an enabled stencil state on such a
                // format, so the typed state is kept but only applied when the
                // pass actually has stencil. The draw mode below is still a
                // pipeline cull mode and applies either way.
                if depth_stencil.format.has_stencil_aspect() {
                    depth_stencil.stencil = stencil_state(stencil);
                }
            }
        }
        if let Some(blend) = self.alpha_blend {
            if let Some(fragment) = descriptor.fragment.as_mut() {
                if let Some(target) = fragment.targets.get_mut(0).and_then(|target| target.as_mut())
                {
                    target.blend = Some(blend);
                }
            }
        }
        if let Some(cull_mode) = self.cull_mode {
            descriptor.primitive.cull_mode = cull_mode;
        }
    }
}

fn stencil_state(stencil: StencilStateRaw) -> StencilState {
    if !stencil.enabled {
        return StencilState {
            front: StencilFaceState::IGNORE,
            back: StencilFaceState::IGNORE,
            read_mask: 0,
            write_mask: 0,
        };
    }
    let face = StencilFaceState {
        compare: stencil_compare(stencil.function),
        fail_op: stencil_operation(stencil.fail_action),
        depth_fail_op: stencil_operation(stencil.z_fail_action),
        pass_op: stencil_operation(stencil.pass_action),
    };
    let (front, back) = match stencil.draw_mode {
        1 => (face, StencilFaceState::IGNORE),
        2 => (StencilFaceState::IGNORE, face),
        _ => (face, face),
    };
    StencilState {
        front,
        back,
        read_mask: stencil.mask,
        write_mask: stencil.mask,
    }
}

/// `NiZBufferProperty::TestFunction` / `ZCompareMode`:
/// ALWAYS=0, LESS=1, EQUAL=2, LESS_EQUAL=3, GREATER=4, NOT_EQUAL=5,
/// GREATER_EQUAL=6, NEVER=7.
///
/// Gamebryo/D3D depth is 0 at the near plane, Bevy renders reverse-Z (1 at the
/// near plane), so the ordered comparisons are mirrored. Equal, Always,
/// Never and NotEqual are orientation-independent.
fn zbuffer_compare(value: u32) -> CompareFunction {
    match value {
        0 => CompareFunction::Always,
        1 => CompareFunction::Greater,
        2 => CompareFunction::Equal,
        3 => CompareFunction::GreaterEqual,
        4 => CompareFunction::Less,
        5 => CompareFunction::NotEqual,
        6 => CompareFunction::LessEqual,
        7 => CompareFunction::Never,
        _ => CompareFunction::Always,
    }
}

/// `NiStencilProperty::TestFunc` / `StencilCompareMode`:
/// NEVER=0, LESS=1, EQUAL=2, LESS_EQUAL=3, GREATER=4, NOT_EQUAL=5,
/// GREATER_EQUAL=6, ALWAYS=7.
fn stencil_compare(value: u32) -> CompareFunction {
    match value {
        0 => CompareFunction::Never,
        1 => CompareFunction::Less,
        2 => CompareFunction::Equal,
        3 => CompareFunction::LessEqual,
        4 => CompareFunction::Greater,
        5 => CompareFunction::NotEqual,
        6 => CompareFunction::GreaterEqual,
        7 => CompareFunction::Always,
        _ => CompareFunction::Always,
    }
}

/// `NiStencilProperty::Action`: KEEP=0, ZERO=1, REPLACE=2, INCREMENT=3,
/// DECREMENT=4, INVERT=5.
fn stencil_operation(value: u32) -> StencilOperation {
    match value {
        0 => StencilOperation::Keep,
        1 => StencilOperation::Zero,
        2 => StencilOperation::Replace,
        3 => StencilOperation::IncrementClamp,
        4 => StencilOperation::DecrementClamp,
        5 => StencilOperation::Invert,
        _ => StencilOperation::Keep,
    }
}

/// D3D/OpenGL blend factors used by `NiAlphaProperty`.
fn blend_factor(value: u32) -> Option<BlendFactor> {
    Some(match value {
        0 => BlendFactor::One,
        1 => BlendFactor::Zero,
        2 => BlendFactor::Src,
        3 => BlendFactor::OneMinusSrc,
        4 => BlendFactor::Dst,
        5 => BlendFactor::OneMinusDst,
        6 => BlendFactor::SrcAlpha,
        7 => BlendFactor::OneMinusSrcAlpha,
        8 => BlendFactor::DstAlpha,
        9 => BlendFactor::OneMinusDstAlpha,
        10 => BlendFactor::SrcAlphaSaturated,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn zbuffer(flags: u16, function: u32) -> ZBuffer {
        ZBuffer {
            flags,
            function,
            ..Default::default()
        }
    }

    fn stencil() -> Stencil {
        Stencil {
            enabled: 1,
            function: 1,
            reference: 3,
            mask: 0xFF,
            fail_action: 0,
            z_fail_action: 2,
            pass_action: 3,
            draw_mode: 3,
            ..Default::default()
        }
    }

    #[test]
    fn zbuffer_flags_and_function_are_typed() {
        let state = RenderState::from_blocks(
            Some(&zbuffer(0x0003, 3)),
            None,
            None,
            None,
            None,
            None,
            None,
        );
        let depth = state.depth.expect("depth state");
        assert!(depth.test);
        assert!(depth.write);
        assert_eq!(depth.function, 3);
        // The pipeline mapping treats the authored function as Gamebryo's
        // TestFunction, not D3D's shifted enum, and mirrors it for Bevy's
        // reverse-Z depth buffer.
        assert_eq!(zbuffer_compare(3), CompareFunction::GreaterEqual);
        assert_eq!(zbuffer_compare(1), CompareFunction::Greater);
        assert_eq!(zbuffer_compare(4), CompareFunction::Less);
        assert_eq!(zbuffer_compare(0), CompareFunction::Always);
        assert_eq!(zbuffer_compare(7), CompareFunction::Never);
    }

    #[test]
    fn stencil_compare_actions_masks_and_draw_mode_are_typed() {
        let state = RenderState::from_blocks(
            None,
            Some(&stencil()),
            None,
            None,
            None,
            None,
            None,
        );
        let raw = state.stencil.expect("stencil state");
        assert!(raw.enabled);
        assert_eq!(raw.function, 1);
        assert_eq!(raw.reference, 3);
        assert_eq!(raw.mask, 0xFF);
        assert_eq!(raw.draw_mode, 3);
        assert_eq!(stencil_compare(0), CompareFunction::Never);
        assert_eq!(stencil_compare(7), CompareFunction::Always);
        assert_eq!(stencil_operation(3), StencilOperation::IncrementClamp);
        assert_eq!(stencil_operation(4), StencilOperation::DecrementClamp);
        let wgpu = stencil_state(raw);
        assert_eq!(wgpu.front.compare, CompareFunction::Less);
        assert_eq!(wgpu.front.pass_op, StencilOperation::IncrementClamp);
        assert_eq!(wgpu.read_mask, 0xFF);
        assert_eq!(state.cull_mode(), Some(None));
    }

    #[test]
    fn stencil_disabled_produces_ignore_state() {
        let mut stencil = stencil();
        stencil.enabled = 0;
        let state = RenderState::from_blocks(
            None,
            Some(&stencil),
            None,
            None,
            None,
            None,
            None,
        );
        let wgpu = stencil_state(state.stencil.expect("stencil"));
        assert_eq!(wgpu.front, StencilFaceState::IGNORE);
        assert_eq!(wgpu.read_mask, 0);
    }

    #[test]
    fn dither_fog_specular_and_shade_flags_are_typed() {
        let dither = Dither {
            flags: 1,
            ..Default::default()
        };
        let fog = Fog {
            flags: 3,
            depth: 12.5,
            color: fiesta_nif::Color3 {
                r: 0.1,
                g: 0.2,
                b: 0.3,
            },
            ..Default::default()
        };
        let specular = Specular {
            flags: 0,
            ..Default::default()
        };
        let shade = Shade {
            flags: 0,
            ..Default::default()
        };
        let state = RenderState::from_blocks(
            None,
            None,
            Some(&dither),
            Some(&fog),
            Some(&specular),
            Some(&shade),
            None,
        );
        assert!(state.dither);
        assert_eq!(state.fog_enabled, Some(true));
        assert_eq!(state.fog_depth, Some(12.5));
        assert_eq!(state.fog_color, Some([0.1, 0.2, 0.3]));
        assert!(!state.specular_enabled);
        assert!(state.flat_shading);
        // specular disabled, flat + dither set.
        assert_eq!(state.shader_flags(), 2 | 4);
    }

    #[test]
    fn alpha_blend_factors_map_to_bevy() {
        // 0x00ED is the standard SRC_ALPHA / INV_SRC_ALPHA blend.
        let alpha = Alpha {
            flags: 0x00ED,
            threshold: 0,
            ..Default::default()
        };
        let state =
            RenderState::from_blocks(None, None, None, None, None, None, Some(&alpha));
        let blend = state.alpha_blend.expect("blend state");
        assert_eq!(blend.color.src_factor, BlendFactor::SrcAlpha);
        assert_eq!(blend.color.dst_factor, BlendFactor::OneMinusSrcAlpha);
        assert_eq!(blend.color.operation, BlendOperation::Add);
        assert!(!state.alpha_blend_gap);
    }

    #[test]
    fn additive_particles_keep_texture_alpha() {
        // 0x000D = SRC_ALPHA / ONE, the Fiesta particle blend. Decoding the
        // nibbles with the wrong shift turns this into ONE / ONE and the
        // particle quads become solid squares.
        let alpha = Alpha {
            flags: 0x000D,
            threshold: 0,
            ..Default::default()
        };
        let state =
            RenderState::from_blocks(None, None, None, None, None, None, Some(&alpha));
        let blend = state.alpha_blend.expect("blend state");
        assert_eq!(blend.color.src_factor, BlendFactor::SrcAlpha);
        assert_eq!(blend.color.dst_factor, BlendFactor::One);
    }

    #[test]
    fn unknown_alpha_factor_is_an_explicit_gap() {
        let alpha = Alpha {
            flags: 0x0001 | (15 << 1) | (7 << 5),
            threshold: 0,
            ..Default::default()
        };
        let state =
            RenderState::from_blocks(None, None, None, None, None, None, Some(&alpha));
        assert!(state.alpha_blend.is_none());
        assert!(state.alpha_blend_gap);
    }

    #[test]
    fn every_alpha_blend_function_maps_or_is_an_explicit_gap() {
        for factor in 0..=11u16 {
            let src = Alpha {
                flags: 0x0001 | (factor << 1),
                threshold: 0,
                ..Default::default()
            };
            let state =
                RenderState::from_blocks(None, None, None, None, None, None, Some(&src));
            if factor < 11 {
                assert!(state.alpha_blend.is_some(), "source factor {factor}");
                assert!(!state.alpha_blend_gap, "source factor {factor}");
            } else {
                assert!(state.alpha_blend.is_none(), "source factor {factor}");
                assert!(state.alpha_blend_gap, "source factor {factor}");
            }

            let dst = Alpha {
                flags: 0x0001 | (factor << 5),
                threshold: 0,
                ..Default::default()
            };
            let state =
                RenderState::from_blocks(None, None, None, None, None, None, Some(&dst));
            if factor < 11 {
                assert!(state.alpha_blend.is_some(), "dest factor {factor}");
                assert!(!state.alpha_blend_gap, "dest factor {factor}");
            } else {
                assert!(state.alpha_blend.is_none(), "dest factor {factor}");
                assert!(state.alpha_blend_gap, "dest factor {factor}");
            }
        }
    }

    #[test]
    fn every_alpha_test_function_and_reference_is_typed() {
        for function in 0..8u16 {
            let alpha = Alpha {
                flags: 0x0200 | (function << 10),
                threshold: 128,
                ..Default::default()
            };
            let state =
                RenderState::from_blocks(None, None, None, None, None, None, Some(&alpha));
            let test = state.alpha_test.expect("alpha test");
            assert_eq!(test.function, function as u32);
            assert!((test.reference - 128.0 / 255.0).abs() < 1.0e-6);
            assert_eq!(state.alpha_mode(), bevy::prelude::AlphaMode::Opaque);
        }

        let blend = Alpha {
            flags: 0x0001 | 0x0200 | (7 << 1) | (7 << 5) | (3 << 10),
            threshold: 0,
            ..Default::default()
        };
        let state =
            RenderState::from_blocks(None, None, None, None, None, None, Some(&blend));
        assert_eq!(state.alpha_mode(), bevy::prelude::AlphaMode::Blend);
        assert_eq!(state.alpha_test.expect("test").function, 3);
    }

    #[test]
    fn render_state_trace_reports_authored_depth_stencil_and_vertex_state() {
        let state = RenderState {
            depth: Some(DepthState {
                test: true,
                write: true,
                function: 3,
            }),
            stencil: Some(StencilStateRaw {
                enabled: true,
                function: 2,
                reference: 5,
                mask: 0xFF,
                fail_action: 0,
                z_fail_action: 1,
                pass_action: 2,
                draw_mode: 1,
            }),
            vertex_color: Some(VertexColorState {
                flags: 0x0001,
                vertex_mode: 1,
                lighting_mode: 0,
            }),
            ..Default::default()
        };
        let trace = state.trace("fixture.nif#7");
        assert!(trace.contains("compare=GreaterEqual"), "{trace}");
        assert!(
            trace.contains("stencil enabled=true function=2 reference=5"),
            "{trace}"
        );
        assert!(trace.contains("draw=1"), "{trace}");
        assert!(
            trace.contains("vertex mode=1 lighting=0 flags=0x1 unlit=true"),
            "{trace}"
        );
    }

    #[test]
    fn material_state_trace_covers_alpha_test_blend_and_vertex_mode() {
        let alpha = Alpha {
            flags: 0x1AEC,
            threshold: 150,
            ..Default::default()
        };
        let state = RenderState::from_blocks(None, None, None, None, None, None, Some(&alpha));
        let trace = state.trace("leaf.nif#851");
        assert!(
            trace.contains("alpha_test function=6 reference=0.588"),
            "{trace}"
        );
        assert!(trace.contains("alpha_blend -"), "{trace}");

        let blend = Alpha {
            // blend enabled, src 6 (SrcAlpha), dst 7 (InvSrcAlpha)
            flags: 0x00ED,
            threshold: 0,
            ..Default::default()
        };
        let state = RenderState::from_blocks(None, None, None, None, None, None, Some(&blend));
        let trace = state.trace("blend.nif#1");
        assert!(
            trace.contains("alpha_blend src=SrcAlpha dst=OneMinusSrcAlpha"),
            "{trace}"
        );
    }

    #[test]
    fn material_state_trace_covers_dither_shade_specular_and_fog() {
        let state = RenderState {
            dither: true,
            flat_shading: true,
            specular_enabled: false,
            fog_enabled: Some(true),
            fog_color: Some([0.25, 0.5, 0.75]),
            fog_depth: Some(12.5),
            ..Default::default()
        };
        let trace = state.trace("fixture.nif#9");
        assert!(
            trace.contains("dither=true flat=true specular=false"),
            "{trace}"
        );
        assert!(trace.contains("fog=Some(true)"), "{trace}");
        assert!(trace.contains("fog_depth=Some(12.5)"), "{trace}");
        // Specular enabled is bit 0, flat shading bit 1, dither bit 2.
        assert_eq!(state.shader_flags(), 0x6);
    }

    #[test]
    fn real_login_nif_render_state_matches_the_authored_properties() {
        let Ok(root) = std::env::var("FIESTA_CLIENT_DIR") else {
            eprintln!("FIESTA_CLIENT_DIR unset: skipping render-state trace");
            return;
        };
        let path =
            std::path::Path::new(&root).join("resmenu/account/LoginBackground.nif");
        let Ok(data) = std::fs::read(&path) else {
            eprintln!("{} missing: skipping render-state trace", path.display());
            return;
        };
        let Ok(nif) = fiesta_nif::parse(&data) else {
            eprintln!("{} unparsable: skipping render-state trace", path.display());
            return;
        };
        let mut checked = false;
        for block in &nif.blocks {
            let properties: &[i32] = match block {
                Block::TriStrips(geom) | Block::TriShape(geom) => &geom.av.properties,
                Block::Node(node) => &node.av.properties,
                _ => continue,
            };
            let state = RenderState::from_properties(&nif, properties);
            let Some(depth) = state.depth else {
                continue;
            };
            let trace = state.trace("login");
            let compare = if depth.test {
                zbuffer_compare(depth.function)
            } else {
                CompareFunction::Always
            };
            assert!(
                trace.contains(&format!("function={}", depth.function)),
                "{trace}"
            );
            assert!(trace.contains(&format!("compare={compare:?}")), "{trace}");
            if let Some(vertex) = state.vertex_color {
                assert!(
                    trace.contains(&format!("lighting={}", vertex.lighting_mode)),
                    "{trace}"
                );
            }
            checked = true;
            break;
        }
        assert!(checked, "login NIF has a depth property");
    }
}
