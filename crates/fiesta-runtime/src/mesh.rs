//! Bevy mesh construction from NIF geometry (F3.7).

use bevy::asset::RenderAssetUsages;
use bevy::mesh::Indices;
use bevy::prelude::*;
use bevy::render::render_resource::PrimitiveTopology;
use fiesta_nif::{AvObject, GeometryData};

pub fn make_mesh(
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    indices: Vec<u32>,
) -> Mesh {
    let vertex_count = positions.len();
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    );

    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);

    if normals.len() == vertex_count {
        mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    }
    if uvs.len() == vertex_count {
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    }

    mesh.insert_indices(Indices::U32(indices));
    mesh
}

#[derive(Default)]
pub struct MeshBuilder {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    pub uvs1: Vec<[f32; 2]>,
    pub indices: Vec<u32>,
}

impl MeshBuilder {
    pub fn add_geometry(&mut self, geom: &GeometryData, av: &AvObject, apply_transform: bool) -> u32 {
        let base = self.positions.len() as u32;
        let m = av.rotation.m;
        let scale = if apply_transform { av.scale } else { 1.0 };
        let t = if apply_transform {
            av.translation
        } else {
            fiesta_nif::Vec3 {
                x: 0.0,
                y: 0.0,
                z: 0.0,
            }
        };

        for (i, vertex) in geom.vertices.iter().enumerate() {
            let x = vertex.x * scale;
            let y = vertex.y * scale;
            let z = vertex.z * scale;

            let (rx, ry, rz) = if apply_transform {
                (
                    m[0] * x + m[1] * y + m[2] * z,
                    m[3] * x + m[4] * y + m[5] * z,
                    m[6] * x + m[7] * y + m[8] * z,
                )
            } else {
                (x, y, z)
            };

            self.positions.push([rx + t.x, ry + t.y, rz + t.z]);

            if let Some(normal) = geom.normals.get(i) {
                let (nx, ny, nz) = if apply_transform {
                    (
                        m[0] * normal.x + m[1] * normal.y + m[2] * normal.z,
                        m[3] * normal.x + m[4] * normal.y + m[5] * normal.z,
                        m[6] * normal.x + m[7] * normal.y + m[8] * normal.z,
                    )
                } else {
                    (normal.x, normal.y, normal.z)
                };
                self.normals.push([nx, ny, nz]);
            }

            if let Some(set) = geom.uvs.first() {
                if let Some(&(u, v)) = set.get(i) {
                    self.uvs.push([u, v]);
                }
            }
            if let Some(set) = geom.uvs.get(1) {
                if let Some(&(u, v)) = set.get(i) {
                    self.uvs1.push([u, v]);
                }
            }
        }

        base
    }

    pub fn add_triangles(&mut self, base: u32, triangles: &[[u16; 3]]) {
        for triangle in triangles {
            self.indices.push(base + triangle[0] as u32);
            self.indices.push(base + triangle[1] as u32);
            self.indices.push(base + triangle[2] as u32);
        }
    }

    pub fn add_strips(&mut self, base: u32, lengths: &[u16], points: &[u16]) {
        let mut offset = 0usize;

        for &length in lengths {
            let length = length as usize;
            for i in 0..length.saturating_sub(2) {
                let a = base + points[offset + i] as u32;
                let b = base + points[offset + i + 1] as u32;
                let c = base + points[offset + i + 2] as u32;

                if i % 2 == 0 {
                    self.indices.extend_from_slice(&[a, b, c]);
                } else {
                    self.indices.extend_from_slice(&[b, a, c]);
                }
            }
            offset += length;
        }
    }

    pub fn bounds(&self) -> Option<(Vec3, Vec3)> {
        if self.positions.is_empty() {
            return None;
        }

        let mut min = Vec3::splat(f32::INFINITY);
        let mut max = Vec3::splat(f32::NEG_INFINITY);

        for position in &self.positions {
            let point = Vec3::from_array(*position);
            min = min.min(point);
            max = max.max(point);
        }

        Some((min, max))
    }
}
