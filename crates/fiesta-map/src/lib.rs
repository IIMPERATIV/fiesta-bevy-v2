//! SHMD scene, terrain INI/HTD and map-manifest parsing.
//!
//! Shared by the runtime and the `mapreport` validation tool so a new map
//! cannot behave differently in the editor and in the game.

pub mod manifest;
pub mod walkable;

pub use walkable::WalkableGround;

use std::path::{Path, PathBuf};

use fiesta_core::{FileAudit, ReasonId};

#[derive(Clone, Debug, Default)]
pub struct Placement {
    pub path: String,
    pub position: [f32; 3],
    pub rotation: [f32; 4],
    pub scale: f32,
}

#[derive(Clone, Debug, Default)]
pub struct Shmd {
    pub sky: Vec<String>,
    pub water: Vec<String>,
    pub ground: Vec<String>,
    pub props: Vec<Placement>,
    pub light: [f32; 3],
    pub fog_density: f32,
    pub fog_color: [f32; 3],
    pub background: [f32; 3],
    pub frustum: f32,
}

#[derive(Clone, Debug, Default)]
pub struct Layer {
    pub name: String,
    pub diffuse: String,
    pub blend: String,
    pub start_x: f32,
    pub start_y: f32,
    pub width: f32,
    pub height: f32,
    pub uv_scale_diffuse: f32,
    pub uv_scale_blend: f32,
}

#[derive(Clone, Debug, Default)]
pub struct TerrainConfig {
    pub height_file: String,
    pub width: usize,
    pub height: usize,
    pub block_width: f32,
    pub block_height: f32,
    pub layers: Vec<Layer>,
}

pub fn parse_shmd(text: &str) -> Shmd {
    let mut audit = FileAudit::default();
    parse_shmd_audited(text, &mut audit, "<memory>")
}

/// Same parser, but every unknown line and every unparsable number is
/// recorded in `audit` instead of being skipped silently (F0-R1).
pub fn parse_shmd_audited(text: &str, audit: &mut FileAudit, name: &str) -> Shmd {
    let mut scene = Shmd::default();
    let lines: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();

    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];
        let where_ = format!("shmd line {}", i + 1);

        if let Some(rest) = line.strip_prefix("Sky ") {
            i = read_paths_audited(&lines, i, rest, &mut scene.sky, audit, name);
        } else if let Some(rest) = line.strip_prefix("Water ") {
            i = read_paths_audited(&lines, i, rest, &mut scene.water, audit, name);
        } else if let Some(rest) = line.strip_prefix("GroundObject ") {
            i = read_paths_audited(&lines, i, rest, &mut scene.ground, audit, name);
        } else if let Some(rest) = line.strip_prefix("GlobalLight ") {
            let values = numbers_audited(rest, audit, name, &where_);
            if values.len() >= 3 {
                scene.light = [values[0], values[1], values[2]];
            } else {
                audit.record_note(name, where_, ReasonId::MapInvalidNumber);
            }
            i += 1;
        } else if let Some(rest) = line.strip_prefix("Fog ") {
            let values = numbers_audited(rest, audit, name, &where_);
            if values.len() >= 4 {
                scene.fog_density = values[0];
                scene.fog_color = [values[1], values[2], values[3]];
            } else {
                audit.record_note(name, where_, ReasonId::MapInvalidNumber);
            }
            i += 1;
        } else if let Some(rest) = line.strip_prefix("BackGroundColor ") {
            let values = numbers_audited(rest, audit, name, &where_);
            if values.len() >= 3 {
                scene.background = [values[0], values[1], values[2]];
            } else {
                audit.record_note(name, where_, ReasonId::MapInvalidNumber);
            }
            i += 1;
        } else if let Some(rest) = line.strip_prefix("Frustum ") {
            let values = numbers_audited(rest, audit, name, &where_);
            if let Some(value) = values.first() {
                scene.frustum = *value;
            } else {
                audit.record_note(name, where_, ReasonId::MapInvalidNumber);
            }
            i += 1;
        } else if line.contains(".nif") {
            // Prop block: "<path> <count>" followed by count placement lines.
            let mut parts = line.rsplitn(2, ' ');
            let count = match parts.next().and_then(|value| value.parse().ok()) {
                Some(count) => count,
                None => {
                    audit.record_note(name, where_, ReasonId::MapInvalidNumber);
                    0
                }
            };
            let path = parts.next().unwrap_or_default().trim();
            i += 1;

            for _ in 0..count {
                if i >= lines.len() {
                    break;
                }
                let where_ = format!("shmd line {}", i + 1);
                let values = numbers_audited(lines[i], audit, name, &where_);
                if values.len() >= 8 {
                    scene.props.push(Placement {
                        path: normalize_path(path),
                        position: [values[0], values[1], values[2]],
                        rotation: [values[3], values[4], values[5], values[6]],
                        scale: values[7],
                    });
                }
                i += 1;
            }
        } else {
            audit.record_note(name, where_, ReasonId::MapUnknownLine);
            i += 1;
        }
    }

    scene
}

fn read_paths_audited(
    lines: &[&str],
    index: usize,
    count: &str,
    out: &mut Vec<String>,
    audit: &mut FileAudit,
    name: &str,
) -> usize {
    let count: usize = match count.trim().parse() {
        Ok(count) => count,
        Err(_) => {
            audit.record_note(
                name,
                format!("shmd line {}", index + 1),
                ReasonId::MapInvalidNumber,
            );
            0
        }
    };
    let mut i = index + 1;
    for _ in 0..count {
        if i >= lines.len() {
            break;
        }
        out.push(normalize_path(lines[i]));
        i += 1;
    }
    i
}

fn numbers_audited(text: &str, audit: &mut FileAudit, name: &str, where_: &str) -> Vec<f32> {
    let mut values = Vec::new();
    for value in text.split_whitespace() {
        match value.parse::<f32>() {
            Ok(number) => values.push(number),
            Err(_) => audit.record_note(name, where_, ReasonId::MapInvalidNumber),
        }
    }
    values
}

fn numbers(text: &str) -> Vec<f32> {
    text.split_whitespace()
        .filter_map(|value| value.parse().ok())
        .collect()
}

pub fn parse_ini(text: &str) -> TerrainConfig {
    let mut audit = FileAudit::default();
    parse_ini_audited(text, &mut audit, "<memory>")
}

/// Same parser, but unknown keys and malformed numbers are recorded
/// instead of falling through to `0.0` without a trace (F0-R1).
pub fn parse_ini_audited(text: &str, audit: &mut FileAudit, name: &str) -> TerrainConfig {
    let mut config = TerrainConfig::default();
    let mut current: Option<Layer> = None;

    for (line_number, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with("//") {
            continue;
        }

        if line.starts_with("#Layer") {
            current = Some(Layer::default());
            continue;
        }
        if line.starts_with('}') {
            if let Some(layer) = current.take() {
                config.layers.push(layer);
            }
            continue;
        }

        let Some((key, value)) = line.split_once(':') else {
            audit.record_note(
                name,
                format!("ini line {}", line_number + 1),
                ReasonId::MapUnknownLine,
            );
            continue;
        };
        let key = key.trim().trim_start_matches('#').trim();
        let value = value.split("//").next().unwrap_or(value).trim();
        let value = value.trim_matches('"');
        let value = value.trim_start_matches("./");
        let where_ = format!("ini line {}: {}", line_number + 1, key);

        match key {
            "HeightFileName" => config.height_file = normalize_path(value),
            "HEIGHTMAP_WIDTH" => {
                config.width = parse_num_audited(value, audit, name, &where_) as usize
            }
            "HEIGHTMAP_HEIGHT" => {
                config.height = parse_num_audited(value, audit, name, &where_) as usize
            }
            "OneBlockWidth" => {
                config.block_width = parse_num_audited(value, audit, name, &where_)
            }
            "OneBlockHeight" => {
                config.block_height = parse_num_audited(value, audit, name, &where_)
            }
            "Name" => {
                if let Some(layer) = &mut current {
                    layer.name = value.to_string();
                }
            }
            "DiffuseFileName" => {
                if let Some(layer) = &mut current {
                    layer.diffuse = normalize_path(value);
                }
            }
            "BlendFileName" => {
                if let Some(layer) = &mut current {
                    layer.blend = normalize_path(value);
                }
            }
            "StartPos_X" => {
                if let Some(layer) = &mut current {
                    layer.start_x = parse_num_audited(value, audit, name, &where_);
                }
            }
            "StartPos_Y" => {
                if let Some(layer) = &mut current {
                    layer.start_y = parse_num_audited(value, audit, name, &where_);
                }
            }
            "Width" => {
                if let Some(layer) = &mut current {
                    layer.width = parse_num_audited(value, audit, name, &where_);
                }
            }
            "Height" => {
                if let Some(layer) = &mut current {
                    layer.height = parse_num_audited(value, audit, name, &where_);
                }
            }
            "UVScaleDiffuse" => {
                if let Some(layer) = &mut current {
                    layer.uv_scale_diffuse = parse_num_audited(value, audit, name, &where_);
                }
            }
            "UVScaleBlend" => {
                if let Some(layer) = &mut current {
                    layer.uv_scale_blend = parse_num_audited(value, audit, name, &where_);
                }
            }
            _ => audit.record_note(name, where_, ReasonId::MapUnknownKey),
        }
    }

    if let Some(layer) = current.take() {
        config.layers.push(layer);
    }

    config
}

fn parse_num_audited(text: &str, audit: &mut FileAudit, name: &str, where_: &str) -> f32 {
    let trimmed = text
        .trim()
        .trim_end_matches(['f', 'F'])
        .parse::<f32>();
    match trimmed {
        Ok(value) => value,
        Err(_) => {
            audit.record_note(name, where_, ReasonId::MapInvalidNumber);
            0.0
        }
    }
}

fn parse_num(text: &str) -> f32 {
    text.trim()
        .trim_end_matches(['f', 'F'])
        .parse()
        .unwrap_or(0.0)
}

pub fn load_htd(path: &Path) -> Option<Vec<f32>> {
    let data = std::fs::read(path).ok()?;
    if data.len() < 4 {
        return None;
    }
    let count = u32::from_le_bytes(data[0..4].try_into().ok()?) as usize;
    if data.len() < 4 + count * 4 {
        return None;
    }

    let mut heights = Vec::with_capacity(count);
    for i in 0..count {
        let offset = 4 + i * 4;
        heights.push(f32::from_le_bytes(
            data[offset..offset + 4].try_into().ok()?,
        ));
    }
    Some(heights)
}

/// Collision grid parsed from a `.shbd` (Shine Block Data) file.
///
/// Layout (verified against the client bytes and the gherblino tooling):
/// - header: i32 `x_size` (bytes per row), i32 `y_size` (rows);
/// - then `x_size * y_size` bytes, one per cell;
/// - each byte packs 8 horizontal collision bits, bit 0 = leftmost pixel;
/// - a set bit is blocked (not walkable), a clear bit is walkable;
/// - rows are stored bottom-up, row 0 is the lowest Fiesta Y, matching the
///   HTD height grid (`index = y * width + x`).
#[derive(Clone, Debug)]
pub struct Shbd {
    pub x_size: usize,
    pub y_size: usize,
    pub data: Vec<u8>,
}

pub fn load_shbd(path: &Path) -> Option<Shbd> {
    Shbd::parse(&std::fs::read(path).ok()?)
}

impl Shbd {
    pub fn parse(data: &[u8]) -> Option<Shbd> {
        if data.len() < 8 {
            return None;
        }
        let x_size = i32::from_le_bytes(data[0..4].try_into().ok()?) as usize;
        let y_size = i32::from_le_bytes(data[4..8].try_into().ok()?) as usize;
        if x_size == 0 || y_size == 0 {
            return None;
        }
        let expected = 8 + x_size * y_size;
        if data.len() < expected {
            return None;
        }
        Some(Shbd {
            x_size,
            y_size,
            data: data[8..expected].to_vec(),
        })
    }

    /// Collision bit at pixel coordinates. `px` spans `0..x_size * 8`,
    /// `py` spans `0..y_size`. Returns `None` outside the grid.
    pub fn blocked_pixel(&self, px: usize, py: usize) -> Option<bool> {
        if py >= self.y_size || px >= self.x_size * 8 {
            return None;
        }
        let byte = *self.data.get(py * self.x_size + px / 8)?;
        Some((byte >> (px % 8)) & 1 != 0)
    }

    /// Whether the Fiesta map-space position `(x, y)` is blocked. `x`/`y`
    /// are the terrain-plane coordinates (height lives in Z, see
    /// `build_terrain`); `block_width`/`block_height` are the terrain cell
    /// size (OneBlockWidth/Height). Eight collision pixels pack into one
    /// cell per axis.
    pub fn blocked_world(&self, x: f32, y: f32, block_width: f32, block_height: f32) -> Option<bool> {
        if block_width <= 0.0 || block_height <= 0.0 {
            return None;
        }
        let px = (x * 8.0 / block_width).floor() as i64;
        let py = (y * 8.0 / block_height).floor() as i64;
        if px < 0 || py < 0 {
            return None;
        }
        self.blocked_pixel(px as usize, py as usize)
    }

    /// Finds the nearest walkable point to `(x, y)`, scanning outward in
    /// expanding rings. Returns the world-space centre of the first clear
    /// pixel, which is a safe spawn/placement position.
    pub fn find_walkable(
        &self,
        x: f32,
        y: f32,
        block_width: f32,
        block_height: f32,
    ) -> Option<(f32, f32)> {
        self.find_walkable_with(x, y, block_width, block_height, |_, _| true)
    }

    /// Like [`Shbd::find_walkable`], but also requires `free(wx, wy)` on the
    /// candidate world point. Callers can layer extra collision (e.g. prop
    /// AABBs) on top of the bitmap without this crate knowing about them.
    pub fn find_walkable_with<F>(
        &self,
        x: f32,
        y: f32,
        block_width: f32,
        block_height: f32,
        free: F,
    ) -> Option<(f32, f32)>
    where
        F: Fn(f32, f32) -> bool,
    {
        if block_width <= 0.0 || block_height <= 0.0 {
            return None;
        }
        let start_px = (x * 8.0 / block_width).floor() as i64;
        let start_py = (y * 8.0 / block_height).floor() as i64;
        let max_r = (self.x_size * 8).max(self.y_size) as i64;

        for r in 0..=max_r {
            for dy in -r..=r {
                for dx in -r..=r {
                    // Only scan the ring boundary; the interior was covered
                    // by smaller radii.
                    if dx != -r && dx != r && dy != -r && dy != r {
                        continue;
                    }
                    let px = start_px + dx;
                    let py = start_py + dy;
                    if px < 0 || py < 0 {
                        continue;
                    }
                    if self.blocked_pixel(px as usize, py as usize) == Some(false) {
                        let wx = (px as f32 + 0.5) * block_width / 8.0;
                        let wy = (py as f32 + 0.5) * block_height / 8.0;
                        if free(wx, wy) {
                            return Some((wx, wy));
                        }
                    }
                }
            }
        }
        None
    }
}

/// Returns positions, normals, uvs and indices in NIF space.
pub fn build_terrain(
    config: &TerrainConfig,
    heights: &[f32],
) -> (
    Vec<[f32; 3]>,
    Vec<[f32; 3]>,
    Vec<[f32; 2]>,
    Vec<u32>,
) {
    let width = config.width;
    let height = config.height;
    let block_width = config.block_width.max(0.001);
    let block_height = config.block_height.max(0.001);

    let mut positions = Vec::with_capacity(width * height);
    let mut normals = Vec::with_capacity(width * height);
    let mut uvs = Vec::with_capacity(width * height);

    for y in 0..height {
        for x in 0..width {
            let index = y * width + x;
            let z = heights.get(index).copied().unwrap_or(0.0);
            let px = x as f32 * block_width;
            let py = y as f32 * block_height;

            positions.push([px, py, z]);
            uvs.push([
                x as f32 / (width - 1).max(1) as f32,
                y as f32 / (height - 1).max(1) as f32,
            ]);

            let left = heights.get(index.saturating_sub(1)).copied().unwrap_or(z);
            let right = heights.get(index + 1).copied().unwrap_or(z);
            let down = heights
                .get(index.saturating_sub(width))
                .copied()
                .unwrap_or(z);
            let up = heights.get(index + width).copied().unwrap_or(z);

            let dx = [2.0 * block_width, 0.0, right - left];
            let dy = [0.0, 2.0 * block_height, up - down];
            // dx cross dy points up in NIF space. The opposite order produced
            // downward normals, which only showed once the terrain was lit.
            let nx = dx[1] * dy[2] - dx[2] * dy[1];
            let ny = dx[2] * dy[0] - dx[0] * dy[2];
            let nz = dx[0] * dy[1] - dx[1] * dy[0];
            let len = (nx * nx + ny * ny + nz * nz).sqrt().max(1e-6);
            normals.push([nx / len, ny / len, nz / len]);
        }
    }

    let mut indices = Vec::with_capacity((width - 1) * (height - 1) * 6);
    for y in 0..height.saturating_sub(1) {
        for x in 0..width.saturating_sub(1) {
            let a = (y * width + x) as u32;
            let b = a + 1;
            let c = a + width as u32;
            let d = c + 1;
            indices.extend_from_slice(&[a, c, b, b, c, d]);
        }
    }

    (positions, normals, uvs, indices)
}

pub fn normalize_path(path: &str) -> String {
    path.trim()
        .trim_matches('"')
        .replace('\\', "/")
        .trim_start_matches("./")
        .to_string()
}

fn client_path(client: &Path, path: &str) -> Option<PathBuf> {
    let path = path
        .replace('\\', "/")
        .trim_start_matches("./")
        .to_string();
    let candidate = client.join(&path);
    if candidate.is_file() {
        Some(candidate)
    } else {
        None
    }
}

struct BakedLayer {
    diffuse: image::RgbaImage,
    mask: Option<image::GrayImage>,
    start_x: f32,
    start_y: f32,
    width: f32,
    height: f32,
    uv_scale: f32,
}

/// Bakes all terrain layers into one RGBA texture using the blend masks.
/// Returns `(rgba, width, height)`.
pub fn bake_terrain(
    config: &TerrainConfig,
    client: &Path,
    flip_mask_x: bool,
    rotate_180: bool,
) -> Option<(Vec<u8>, u32, u32)> {
    let mut layers = Vec::new();

    for layer in &config.layers {
        let diffuse_path = client_path(client, &layer.diffuse)?;
        let diffuse = image::open(&diffuse_path).ok()?.to_rgba8();
        let mask = if layer.blend.is_empty() {
            None
        } else {
            client_path(client, &layer.blend)
                .and_then(|path| image::open(path).ok())
                .map(|image| image.to_luma8())
        };

        layers.push(BakedLayer {
            diffuse,
            mask,
            start_x: layer.start_x,
            start_y: layer.start_y,
            width: layer.width.max(1.0),
            height: layer.height.max(1.0),
            uv_scale: layer.uv_scale_diffuse.max(0.01),
        });
    }

    if layers.is_empty() {
        return None;
    }

    // Keep the bake aspect close to the terrain aspect. Adl is roughly
    // 2:1 (951x476), Rou is square (257x257); a fixed 2048x1024 bake
    // squashes square terrain vertically and shifts the visible texture
    // features relative to the heightmap.
    let world_width = (config.width.saturating_sub(1) as f32) * config.block_width;
    let world_height = (config.height.saturating_sub(1) as f32) * config.block_height;
    let aspect = if world_width > 0.0 {
        (world_height / world_width).clamp(0.25, 4.0)
    } else {
        1.0
    };
    let bake_width = 2048u32;
    let bake_height = ((bake_width as f32 * aspect).round() as u32).clamp(256, 4096);
    let mut out = vec![0u8; (bake_width * bake_height * 4) as usize];

    println!("baking terrain: {} layers", layers.len());

    for ty in 0..bake_height {
        let v = ty as f32 / (bake_height - 1) as f32;
        let cell_y = v * (config.height - 1) as f32;
        let world_y = cell_y * config.block_height;

        for tx in 0..bake_width {
            let u = tx as f32 / (bake_width - 1) as f32;
            let cell_x = u * (config.width - 1) as f32;
            let world_x = cell_x * config.block_width;
            let mask_x = if flip_mask_x {
                (config.width - 1) as f32 - cell_x
            } else {
                cell_x
            };

            let mut color = [1.0f32, 0.0, 1.0];
            let mut base = false;

            for layer in &layers {
                if mask_x < layer.start_x || mask_x >= layer.start_x + layer.width {
                    continue;
                }
                if cell_y < layer.start_y || cell_y >= layer.start_y + layer.height {
                    continue;
                }

                let du = world_x / (config.block_width * layer.uv_scale);
                let dv = world_y / (config.block_height * layer.uv_scale);
                let diffuse = sample_rgba(&layer.diffuse, du, dv);

                if !base {
                    color = diffuse;
                    base = true;
                } else if let Some(mask) = &layer.mask {
                    let mu = (mask_x - layer.start_x) / layer.width;
                    let mv = (cell_y - layer.start_y) / layer.height;
                    let weight = sample_mask(mask, mu, mv);
                    color[0] += (diffuse[0] - color[0]) * weight;
                    color[1] += (diffuse[1] - color[1]) * weight;
                    color[2] += (diffuse[2] - color[2]) * weight;
                } else {
                    color = diffuse;
                }
            }

            let index = ((ty * bake_width + tx) * 4) as usize;
            out[index] = (color[0].clamp(0.0, 1.0) * 255.0) as u8;
            out[index + 1] = (color[1].clamp(0.0, 1.0) * 255.0) as u8;
            out[index + 2] = (color[2].clamp(0.0, 1.0) * 255.0) as u8;
            out[index + 3] = 255;
        }
    }

    if rotate_180 {
        let row_bytes = bake_width as usize * 4;
        let mut rotated = vec![0u8; out.len()];
        for y in 0..bake_height as usize {
            let src_y = bake_height as usize - 1 - y;
            for x in 0..bake_width as usize {
                let src = src_y * row_bytes + (bake_width as usize - 1 - x) * 4;
                let dst = y * row_bytes + x * 4;
                rotated[dst..dst + 4].copy_from_slice(&out[src..src + 4]);
            }
        }
        out = rotated;
    }

    Some((out, bake_width, bake_height))
}

fn sample_rgba(image: &image::RgbaImage, u: f32, v: f32) -> [f32; 3] {
    let width = image.width() as i64;
    let height = image.height() as i64;
    if width == 0 || height == 0 {
        return [0.0; 3];
    }

    let x = ((u.rem_euclid(1.0) * width as f32) as i64).rem_euclid(width);
    let y = ((v.rem_euclid(1.0) * height as f32) as i64).rem_euclid(height);
    let pixel = image.get_pixel(x as u32, y as u32);

    [
        pixel[0] as f32 / 255.0,
        pixel[1] as f32 / 255.0,
        pixel[2] as f32 / 255.0,
    ]
}

fn sample_mask(image: &image::GrayImage, u: f32, v: f32) -> f32 {
    if !(0.0..1.0).contains(&u) || !(0.0..1.0).contains(&v) {
        return 0.0;
    }
    if image.width() == 0 || image.height() == 0 {
        return 0.0;
    }

    let x = ((u * image.width() as f32) as u32).min(image.width() - 1);
    let y = ((v * image.height() as f32) as u32).min(image.height() - 1);
    image.get_pixel(x, y)[0] as f32 / 255.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_shmd_scene_blocks() {
        let text = r#"
            Sky 1
            .\resmap\nifs\Common\sky.nif
            Water 1
            .\resmap\nifs\Common\water.nif
            GroundObject 1
            .\resmap\field\Rou\Rou_ground.nif
            GlobalLight 0.5 0.6 0.7
            Fog 0.6 0.1 0.2 0.3
            BackGroundColor 0.1 0.2 0.3
            Frustum 1000
            .\resmap\field\Rou\prop.nif 1
            10 20 30 0 0 0 1 0.5
        "#;
        let scene = parse_shmd(text);
        assert_eq!(scene.sky, vec!["resmap/nifs/Common/sky.nif"]);
        assert_eq!(scene.water, vec!["resmap/nifs/Common/water.nif"]);
        assert_eq!(scene.ground, vec!["resmap/field/Rou/Rou_ground.nif"]);
        assert_eq!(scene.light, [0.5, 0.6, 0.7]);
        assert!((scene.fog_density - 0.6).abs() < 1e-6);
        assert_eq!(scene.background, [0.1, 0.2, 0.3]);
        assert_eq!(scene.frustum, 1000.0);
        assert_eq!(scene.props.len(), 1);
        let prop = &scene.props[0];
        assert_eq!(prop.path, "resmap/field/Rou/prop.nif");
        assert_eq!(prop.position, [10.0, 20.0, 30.0]);
        assert_eq!(prop.rotation, [0.0, 0.0, 0.0, 1.0]);
        assert_eq!(prop.scale, 0.5);
    }

    #[test]
    fn terrain_normals_point_up() {
        let config = TerrainConfig {
            width: 2,
            height: 2,
            block_width: 50.0,
            block_height: 50.0,
            ..Default::default()
        };
        let (_, normals, _, _) = build_terrain(&config, &[0.0, 0.0, 0.0, 0.0]);
        assert!(normals.iter().all(|normal| normal[2] > 0.99));
    }

    #[test]
    fn parses_terrain_layers() {
        let text = r#"
            #HeightFileName : ".\resmap\field\Rou\Rou.HTD"
            #HEIGHTMAP_WIDTH : 257
            #HEIGHTMAP_HEIGHT : 257
            #OneBlockWidth : 50.0f
            #OneBlockHeight : 50.0f
            #Layer
            {
                #Name :01 ground
                #DiffuseFileName :".\resmap\fieldTexture\L2_D.dds"
                #BlendFileName :".\resmap\fieldtexture\L1_A.BMP"
                #StartPos_X :0.0f
                #StartPos_Y :0.0f
                #Width :257.0f
                #Height :257.0f
                #UVScaleDiffuse :5f
                #UVScaleBlend :1.0f
            }
        "#;
        let config = parse_ini(text);
        assert_eq!(config.height_file, "resmap/field/Rou/Rou.HTD");
        assert_eq!(config.width, 257);
        assert_eq!(config.height, 257);
        assert_eq!(config.block_width, 50.0);
        assert_eq!(config.layers.len(), 1);
        let layer = &config.layers[0];
        assert_eq!(layer.name, "01 ground");
        assert_eq!(layer.diffuse, "resmap/fieldTexture/L2_D.dds");
        assert_eq!(layer.blend, "resmap/fieldtexture/L1_A.BMP");
        assert_eq!(layer.uv_scale_diffuse, 5.0);
    }

    #[test]
    fn shbd_parses_header_and_pixels() {
        let mut data = vec![0u8; 8 + 4 * 8];
        data[0..4].copy_from_slice(&4i32.to_le_bytes());
        data[4..8].copy_from_slice(&8i32.to_le_bytes());
        // Row 0 (lowest Y), byte 0: only bit 0 set -> pixel 0 blocked.
        data[8] = 0b0000_0001;

        let shbd = Shbd::parse(&data).unwrap();
        assert_eq!(shbd.x_size, 4);
        assert_eq!(shbd.y_size, 8);
        assert_eq!(shbd.data.len(), 32);

        assert_eq!(shbd.blocked_pixel(0, 0), Some(true));
        assert_eq!(shbd.blocked_pixel(1, 0), Some(false));
        // bit 0 of byte 1 is pixel 8.
        assert_eq!(shbd.blocked_pixel(8, 0), Some(false));
        // Row 1 byte 1 is untouched.
        assert_eq!(shbd.blocked_pixel(0, 1), Some(false));
        // Out of range.
        assert_eq!(shbd.blocked_pixel(0, 8), None);
        assert_eq!(shbd.blocked_pixel(32, 0), None);
    }

    #[test]
    fn shbd_world_maps_cell_to_pixels() {
        // 8x8 cells, block 50 -> 8 pixels per cell, pixel = world / 6.25.
        let mut data = vec![0u8; 8 + 8 * 8];
        data[0..4].copy_from_slice(&8i32.to_le_bytes());
        data[4..8].copy_from_slice(&8i32.to_le_bytes());
        // Row 3, byte 2 (pixels 16..23): set bit 1 -> pixel 17 blocked.
        data[8 + 3 * 8 + 2] = 1 << 1;

        let shbd = Shbd::parse(&data).unwrap();
        assert_eq!(
            shbd.blocked_world(17.0 * 6.25, 3.0 * 6.25, 50.0, 50.0),
            Some(true)
        );
        assert_eq!(
            shbd.blocked_world(16.0 * 6.25, 3.0 * 6.25, 50.0, 50.0),
            Some(false)
        );
        // Below the grid and outside the block size.
        assert_eq!(shbd.blocked_world(-1.0, 0.0, 50.0, 50.0), None);
        assert_eq!(shbd.blocked_world(0.0, 0.0, 0.0, 50.0), None);
    }

    #[test]
    fn shbd_find_walkable_skips_blocked_ring() {
        // 8x8 cells, block 50. Everything blocked except one clear pixel at
        // world cell (2, 1) -> pixel (16, 8).
        let mut data = vec![0xFFu8; 8 + 8 * 8];
        data[0..4].copy_from_slice(&8i32.to_le_bytes());
        data[4..8].copy_from_slice(&8i32.to_le_bytes());
        let row = 1;
        let col = 2;
        data[8 + row * 8 + col] &= !(1 << 0); // clear pixel 16.

        let shbd = Shbd::parse(&data).unwrap();

        // Start on a blocked pixel and search outward.
        let start = (0.0f32, 0.0f32);
        let found = shbd.find_walkable(start.0, start.1, 50.0, 50.0);
        let (wx, wy) = found.expect("a walkable pixel exists");
        // The found point must itself be walkable.
        assert!(!shbd.blocked_world(wx, wy, 50.0, 50.0).unwrap());
        // The clear pixel is at px=16 (col 2, bit 0), py=1 (row 1).
        assert_eq!(wx, (16.0 + 0.5) * 50.0 / 8.0);
        assert_eq!(wy, (1.0 + 0.5) * 50.0 / 8.0);
    }

    #[test]
    fn shbd_find_walkable_with_rejects_predicate_cells() {
        // Two clear pixels: (16, 1) and (17, 1). The predicate rejects the
        // first, so the search must fall through to the second.
        let mut data = vec![0xFFu8; 8 + 8 * 8];
        data[0..4].copy_from_slice(&8i32.to_le_bytes());
        data[4..8].copy_from_slice(&8i32.to_le_bytes());
        let row = 1;
        let col = 2;
        data[8 + row * 8 + col] &= !((1 << 0) | (1 << 1));

        let shbd = Shbd::parse(&data).unwrap();
        let rejected = (16.0f32 + 0.5) * 50.0 / 8.0;
        let found = shbd
            .find_walkable_with(0.0, 0.0, 50.0, 50.0, |wx, _| (wx - rejected).abs() > 1e-3)
            .expect("a second clear pixel exists");
        assert_eq!(found.0, (17.0 + 0.5) * 50.0 / 8.0);
        assert_eq!(found.1, (1.0 + 0.5) * 50.0 / 8.0);
    }

    #[test]
    fn shmd_unknown_line_is_documented() {
        let mut audit = FileAudit::default();
        let scene = parse_shmd_audited("Mystery 1 2\nSky 0\n", &mut audit, "test.shmd");
        assert!(scene.sky.is_empty());
        assert_eq!(audit.notes.len(), 1);
        assert_eq!(audit.notes[0].2, ReasonId::MapUnknownLine);
    }

    #[test]
    fn ini_invalid_number_is_documented_instead_of_silent_zero() {
        let mut audit = FileAudit::default();
        let config = parse_ini_audited(
            "#Layer X\nHEIGHTMAP_WIDTH: nope\nBogus: 1\n}",
            &mut audit,
            "test.ini",
        );
        assert_eq!(config.width, 0);
        assert!(audit
            .notes
            .iter()
            .any(|(_, _, reason)| *reason == ReasonId::MapInvalidNumber));
        assert!(audit
            .notes
            .iter()
            .any(|(_, _, reason)| *reason == ReasonId::MapUnknownKey));
    }
}
