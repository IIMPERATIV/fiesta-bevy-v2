//! Validate a Fiesta SHMD and every asset reference it makes.
//!
//! Usage:
//!   mapreport eld
//!   mapreport eld --client <root>
//!   mapreport <path>.shmd --client <root>
//!   mapreport rou --manifest maps/manifest.ini

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

use fiesta_map::{manifest, parse_ini, parse_shmd};
use fiesta_map::{load_htd, load_shbd};
use fiesta_nif::{Block, Nif};

fn main() {
    let options = match Options::parse() {
        Ok(options) => options,
        Err(error) => {
            eprintln!("mapreport: {error}");
            std::process::exit(5);
        }
    };
    if let Err(error) = run(options) {
        eprintln!("mapreport: {error}");
        std::process::exit(5);
    }
}

struct Options {
    map: String,
    client: Option<PathBuf>,
    manifest: Option<PathBuf>,
}

impl Options {
    fn parse() -> Result<Self, String> {
        let mut map = None;
        let mut client = None;
        let mut manifest_path = None;
        let mut args = std::env::args().skip(1);
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--client" => client = args.next().map(PathBuf::from),
                "--manifest" => manifest_path = args.next().map(PathBuf::from),
                "--help" | "-h" => {
                    println!(
                        "mapreport <map-name|shmd> [--client <root>] [--manifest <path>]"
                    );
                    std::process::exit(0);
                }
                other => {
                    if map.is_some() {
                        return Err(format!("unexpected argument {other:?}"));
                    }
                    map = Some(other.to_string());
                }
            }
        }
        let map = map.ok_or("missing map name or SHMD path")?;
        Ok(Self {
            map,
            client,
            manifest: manifest_path,
        })
    }
}

fn run(options: Options) -> Result<(), String> {
    let manifest_path = options
        .manifest
        .clone()
        .or_else(manifest::find_manifest);
    let manifest = match &manifest_path {
        Some(path) => Some(manifest::load(path)?),
        None => None,
    };

    let map_path = PathBuf::from(&options.map);
    let (shmd_path, entry) = if map_path.is_file() {
        (map_path, None)
    } else if map_path
        .to_string_lossy()
        .to_ascii_lowercase()
        .ends_with(".shmd")
    {
        return Err(format!("SHMD not found: {}", map_path.display()));
    } else {
        let manifest = manifest.ok_or_else(|| {
            format!(
                "unknown map {:?}: no manifest found (set MAP_MANIFEST)",
                options.map
            )
        })?;
        let entry = manifest
            .get(&options.map)
            .ok_or_else(|| format!("unknown map {:?} in manifest", options.map))?
            .clone();
        let client = entry
            .client
            .clone()
            .map(|path| manifest::resolve_client_path(&path))
            .or_else(|| options.client.clone())
            .or_else(|| local_client_root(&map_path))
            .ok_or("cannot determine client root")?;
        let shmd = manifest::resolve_shmd(&client, &entry.shmd)
            .ok_or_else(|| format!("SHMD not found: {} (client {})", entry.shmd, client.display()))?;
        (shmd, Some(entry))
    };

    let client = entry
        .as_ref()
        .and_then(|entry| entry.client.clone())
        .map(|path| manifest::resolve_client_path(&path))
        .or(options.client)
        .or_else(|| local_client_root(&shmd_path))
        .ok_or("cannot determine client root")?;
    let local_root = local_client_root(&shmd_path);
    let mut roots = Vec::new();
    if let Some(local) = &local_root {
        roots.push(local.clone());
    }
    if !roots.iter().any(|root| root == &client) {
        roots.push(client.clone());
    }
    let prefer_client: HashSet<String> = entry
        .as_ref()
        .map(|entry| {
            entry
                .prefer_client
                .iter()
                .cloned()
                .collect::<HashSet<_>>()
        })
        .unwrap_or_default();

    let text = std::fs::read_to_string(&shmd_path)
        .map_err(|error| format!("read {}: {error}", shmd_path.display()))?;
    let scene = parse_shmd(&text);

    println!("map: {}", options.map);
    println!("shmd: {}", shmd_path.display());
    println!("client: {}", client.display());
    if let Some(local) = &local_root {
        println!("local root: {}", local.display());
    }
    if let Some(path) = &manifest_path {
        println!("manifest: {}", path.display());
    }

    let mut missing = BTreeSet::new();
    let mut broken: Vec<(PathBuf, String)> = Vec::new();
    let mut versions: BTreeMap<String, usize> = BTreeMap::new();
    let mut unique_nifs = BTreeSet::new();
    let mut parsed_nifs: HashMap<PathBuf, Option<usize>> = HashMap::new();
    let mut feature_nifs = FeatureCounts::default();

    let mut all_refs: Vec<(&str, String)> = Vec::new();
    for path in &scene.sky {
        all_refs.push(("sky", path.clone()));
    }
    for path in &scene.water {
        all_refs.push(("water", path.clone()));
    }
    for path in &scene.ground {
        all_refs.push(("ground", path.clone()));
    }
    for placement in &scene.props {
        all_refs.push(("prop", placement.path.clone()));
    }

    for (_kind, relative) in &all_refs {
        let Some(path) = resolve_ref(&roots, relative, &prefer_client) else {
            missing.insert(relative.clone());
            continue;
        };
        let key = std::fs::canonicalize(&path).unwrap_or_else(|_| path.clone());
        if unique_nifs.insert(key.clone()) {
            match std::fs::read(&path) {
                Ok(data) => match fiesta_nif::parse(&data) {
                    Ok(nif) => {
                        versions
                            .entry(nif.header.version_text())
                            .and_modify(|count| *count += 1)
                            .or_insert(1);
                        let triangles = nif_triangles(&nif);
                        let counts = feature_counts(&nif);
                        feature_nifs.add(&counts);
                        parsed_nifs.insert(key.clone(), Some(triangles));
                    }
                    Err(error) => {
                        if let Ok(header) = fiesta_nif::parse_header(&data) {
                            versions
                                .entry(header.version_text())
                                .and_modify(|count| *count += 1)
                                .or_insert(1);
                        }
                        broken.push((path.clone(), error.to_string()));
                        parsed_nifs.insert(key.clone(), None);
                    }
                },
                Err(error) => broken.push((path.clone(), format!("read: {error}"))),
            }
        }
    }

    let unique_triangles: usize = parsed_nifs.values().flatten().sum();
    let mut scene_triangles = 0usize;
    for (_, relative) in &all_refs {
        let Some(path) = resolve_ref(&roots, relative, &prefer_client) else {
            continue;
        };
        let key = std::fs::canonicalize(&path).unwrap_or(path);
        if let Some(Some(triangles)) = parsed_nifs.get(&key) {
            scene_triangles += *triangles;
        }
    }

    let mut terrain_layers = 0usize;
    let mut terrain_htd = None;
    let ini_path = shmd_path.with_extension("ini");
    if let Ok(ini_bytes) = std::fs::read(&ini_path) {
        let config = parse_ini(&String::from_utf8_lossy(&ini_bytes));
        terrain_layers = config.layers.len();
        if !config.height_file.is_empty() {
            let htd = resolve_ref(&roots, &config.height_file, &prefer_client);
            match htd {
                Some(path) => match load_htd(&path) {
                    Some(heights) => {
                        terrain_htd = Some((
                            path,
                            config.width,
                            config.height,
                            heights.len(),
                            config.block_width,
                            config.block_height,
                        ));
                    }
                    None => broken.push((path, "invalid HTD".to_string())),
                },
                None => {
                    missing.insert(config.height_file.clone());
                }
            }
        }
        for layer in &config.layers {
            if !layer.diffuse.is_empty()
                && resolve_ref(&roots, &layer.diffuse, &prefer_client).is_none()
            {
                missing.insert(layer.diffuse.clone());
            }
            if !layer.blend.is_empty()
                && resolve_ref(&roots, &layer.blend, &prefer_client).is_none()
            {
                missing.insert(layer.blend.clone());
            }
        }
    }

    let mut terrain_shbd = None;
    let shbd_path = shmd_path.with_extension("shbd");
    if shbd_path.is_file() {
        match load_shbd(&shbd_path) {
            Some(shbd) => {
                let blocked = shbd
                    .data
                    .iter()
                    .map(|byte| byte.count_ones() as usize)
                    .sum::<usize>();
                let walkable = shbd.x_size * shbd.y_size * 8 - blocked;
                terrain_shbd = Some((shbd_path, shbd.x_size, shbd.y_size, blocked, walkable));
            }
            None => broken.push((shbd_path, "invalid SHBD".to_string())),
        }
    } else if terrain_htd.is_some() {
        missing.insert(shbd_path.to_string_lossy().into_owned());
    }

    println!(
        "scene: {} sky, {} water, {} ground, {} props, {} refs, {} unique NIFs",
        scene.sky.len(),
        scene.water.len(),
        scene.ground.len(),
        scene.props.len(),
        all_refs.len(),
        unique_nifs.len()
    );
    if let Some((path, width, height, samples, block_width, block_height)) = terrain_htd.as_ref() {
        println!(
            "terrain: {}x{} blocks ({} samples, {:.2}x{:.2}), {} layers, HTD {}",
            width,
            height,
            samples,
            block_width,
            block_height,
            terrain_layers,
            path.display()
        );
    } else {
        println!("terrain: none ({} INI layers)", terrain_layers);
    }
    if let Some((path, x_size, y_size, blocked, walkable)) = &terrain_shbd {
        println!(
            "collision: {}x{} cells ({} blocked, {} walkable bits), SHBD {}",
            x_size,
            y_size,
            blocked,
            walkable,
            path.display()
        );
    } else if terrain_htd.is_some() {
        println!("collision: none");
    }
    println!(
        "versions: {}",
        versions
            .iter()
            .map(|(version, count)| format!("{version}={count}"))
            .collect::<Vec<_>>()
            .join(", ")
    );
    println!(
        "triangles: {unique_triangles} unique, {scene_triangles} instanced scene estimate"
    );
    println!(
        "features: transform={} uv={} morph={} particles={} managers={} multi_target={}",
        feature_nifs.transform,
        feature_nifs.uv,
        feature_nifs.morph,
        feature_nifs.particles,
        feature_nifs.managers,
        feature_nifs.multi_target
    );

    if !missing.is_empty() {
        println!("missing ({}):", missing.len());
        for path in &missing {
            println!("  - {path}");
        }
    }
    if !broken.is_empty() {
        println!("broken ({}):", broken.len());
        for (path, error) in &broken {
            println!("  - {}: {error}", path.display());
        }
    }

    if !missing.is_empty() {
        std::process::exit(2);
    }
    if !broken.is_empty() {
        std::process::exit(3);
    }
    Ok(())
}

fn local_client_root(map_path: &Path) -> Option<PathBuf> {
    map_path
        .ancestors()
        .find(|path| {
            path.file_name()
                .map(|name| name.eq_ignore_ascii_case("resmap"))
                .unwrap_or(false)
        })
        .and_then(Path::parent)
        .map(Path::to_path_buf)
}

fn resolve_ref(
    roots: &[PathBuf],
    relative: &str,
    prefer_client: &HashSet<String>,
) -> Option<PathBuf> {
    let relative = relative
        .replace('\\', "/")
        .trim_start_matches("./")
        .to_string();
    let prefer_client = prefer_client.contains(&manifest::normalize_asset_path(&relative));
    if prefer_client {
        roots
            .iter()
            .rev()
            .map(|root| root.join(&relative))
            .find(|candidate| candidate.is_file())
    } else {
        roots
            .iter()
            .map(|root| root.join(&relative))
            .find(|candidate| candidate.is_file())
    }
}

fn nif_triangles(nif: &Nif) -> usize {
    nif.blocks
        .iter()
        .map(|block| match block {
            Block::TriShapeData(data) => data.triangles.len(),
            Block::TriStripsData(data) => data
                .strip_lengths
                .iter()
                .map(|&length| length.saturating_sub(2) as usize)
                .sum(),
            _ => 0,
        })
        .sum()
}

#[derive(Default)]
struct FeatureCounts {
    transform: usize,
    uv: usize,
    morph: usize,
    particles: usize,
    managers: usize,
    multi_target: usize,
}

impl FeatureCounts {
    fn add(&mut self, other: &FeatureCounts) {
        self.transform += other.transform;
        self.uv += other.uv;
        self.morph += other.morph;
        self.particles += other.particles;
        self.managers += other.managers;
        self.multi_target += other.multi_target;
    }
}

fn feature_counts(nif: &Nif) -> FeatureCounts {
    let mut counts = FeatureCounts::default();
    for block in &nif.blocks {
        match block {
            Block::TransformController(_) | Block::KeyframeController(_) => {
                counts.transform += 1
            }
            Block::TextureTransformController(_) => counts.uv += 1,
            Block::GeomMorpherController(_) => counts.morph += 1,
            Block::ParticleSystem(_) => counts.particles += 1,
            Block::MultiTargetTransformController(_) => counts.multi_target += 1,
            _ => {}
        }
    }
    // `NiControllerManager` has no typed block yet, so count it from the
    // header histogram when the body parser succeeded.
    if let Some(count) = nif
        .header
        .type_histogram()
        .get("NiControllerManager")
        .copied()
    {
        counts.managers += count;
    }
    counts
}
