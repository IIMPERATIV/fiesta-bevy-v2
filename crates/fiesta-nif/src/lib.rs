//! Reader for Gamebryo NIF files used by Fiesta Online.
//!
//! Fiesta ships NIF version 20.0.0.4 with the NetImmerse-era block set
//! (`NiTriStrips`, `NiSkinInstance`, `NiTexturingProperty`, ...).
//!
//! Current scope: header, block table and the static geometry block set.
//! Skin, textures and animation blocks follow.

mod blocks;
pub mod capability;
mod error;
mod file;
mod header;
pub mod kfm;
pub mod manifest;
mod reader;
pub mod refs;

pub use blocks::{
    Alpha, AlphaController, AvObject, AvObjectPalette, BSplineBasisData,
    BSplineCompTransformInterpolator,
    BSplineData, BillboardNode, Block, BlockRef, BoneData, BoneLodController, BoolData,
    BoolInterpolator, BoolKey, BooleanExtra, BoundingVolume, Camera, BSplineCompFloatInterpolator,
    BSplineCompPoint3Interpolator, BlendAccumTransformInterpolator, BlendBoolInterpolator,
    BlendFloatInterpolator, BlendInterpolator, BlendItem, CollisionData, CollisionMode, Color3,
    Color4, ColorData, ColorExtra, ColorKey, ControlledBlock, ControllerManager,
    ControllerSequence, Dither,
    DynamicEffect,
    FlipController, FloatData, FloatExtra, FloatInterpolator, FloatKey, Fog,
    GeomMorpherController, GeometryData, IntegerExtra, IntegersExtra, KeyframeData, Light, LodNode,
    LookAtInterpolator, Material, MaterialColorController, Mat33, MeshParticleData, MipMap,
    MorphData, MorphTarget,
    MultiTargetTransformController, Node, NodeSet, ObjectNet, PSysAgeDeathModifier,
    PSysBoundUpdateModifier, PSysBoxEmitter, PSysBombModifier, PSysCollider, PSysColliderManager,
    PSysColorModifier,
    PSysCtlrKind, PSysData, PSysDragModifier, PSysEmitter, PSysEmitterCtlr, PSysEmitterCtlrData,
    PSysGravityModifier, PSysGrowFadeModifier,
    PSysMeshEmitter, PSysModifier, PSysPlanarCollider, PSysRotationModifier, PSysSpawnModifier,
    PSysSphereEmitter, PSysCylinderEmitter, PSysVolumeEmitter, Palette, ParticleInfo, ParticleSystem,
    PathInterpolator, PixelChannel,
    PixelData, PixelFormatInfo, Point3Interpolator, PointLight, Portal, PosData, PropagationMode,
    QuatKey, SpotLight,
    RangeLodData, Room, RoomGroup, Shade, ShaderTexDesc, SkinData, SkinInfo, SkinInfoSet,
    SkinInstance, SkinPartition, SkinPartitionBlock, SortAdjustNode, SourceTexture, Specular,
    ShaderExtra, ShaderConstants, ToonExtra, Stencil, StringExtra, StringPalette, TexDesc, TextKey, TextKeyExtra,
    TextureEffect,
    TextureTransformController, Texturing, TimeController, TransformController,
    TransformInterpolator, TriGeom, TriShapeData, TriStripsData, Vec3, Vec3Key, VertexColor,
    VisController, ZBuffer,
};
pub use error::NifError;
pub use file::{
    FOOTER, Nif, audit_nif, documented_fields, parse, parse_traced, parse_with_audit,
};
pub use refs::{block_references, reachable_blocks};
pub use capability::{CapabilityReport, CapabilityStatus, TypeCapability};
pub use kfm::{parse_kfm, Animation as KfmAnimation, Kfm, KfmError};
pub use header::{NifHeader, VERSION_20_0_0_4, parse_header};
