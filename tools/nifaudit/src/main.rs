//! Corpus-wide NIF translation audit.
//!
//! This tool deliberately separates parser coverage from runtime coverage.
//! It joins exact corpus counts against `specs::spec`, so a type cannot look
//! "supported" merely because the parser decoded it.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use fiesta_nif::Block;
use fiesta_nif::manifest as specs;
use fiesta_nif::manifest::{ALL_TYPES, Decode, Stage, Verify};
use serde_json::json;

#[derive(Clone, Debug)]
struct Corpus {
    label: String,
    root: PathBuf,
}

#[derive(Clone, Debug, Default)]
struct TypeCount {
    instances: u64,
    files: u64,
    opaque: u64,
}

#[derive(Default)]
struct CorpusResult {
    label: String,
    root: PathBuf,
    files: u64,
    header_ok: u64,
    body_ok: u64,
    blocks: u64,
    opaque_blocks: u64,
    types: BTreeMap<String, TypeCount>,
    counters: BTreeMap<String, u64>,
    failures: Vec<String>,
    aliases: BTreeMap<String, u64>,
    detail_candidates: Vec<String>,
    detail_linear: u64,
    detail_nonlinear: u64,
    uv_candidates: Vec<String>,
    uv_shader_map: u64,
    uv_authored: u64,
    color_candidates: Vec<String>,
    color_diffuse: u64,
    color_emissive: u64,
    color_ambient: u64,
    color_specular: u64,
    color_other: u64,
    color_sources: BTreeMap<String, u64>,
    color_data_examples: Vec<String>,
    color_data_total: u64,
    color_data_modes: BTreeMap<u32, u64>,
    color_data_refs: BTreeMap<String, u64>,
    color_data_text_examples: Vec<String>,
    slot_counts: BTreeMap<String, u64>,
    slot_examples: Vec<String>,
    effect_counts: BTreeMap<String, u64>,
    effect_examples: Vec<String>,
    light_counts: BTreeMap<String, u64>,
    light_examples: Vec<String>,
    documented_fields: BTreeMap<String, u64>,
    documented_field_total: u64,
    reachable_blocks: u64,
    orphan_blocks: u64,
    orphan_types: BTreeMap<String, u64>,
    rootless_files: u64,
}

impl CorpusResult {
    fn count(&self, name: &str) -> u64 {
        self.types.get(name).map(|t| t.instances).unwrap_or(0)
    }

    fn files_for(&self, name: &str) -> u64 {
        self.types.get(name).map(|t| t.files).unwrap_or(0)
    }

    fn opaque_for(&self, name: &str) -> u64 {
        self.types.get(name).map(|t| t.opaque).unwrap_or(0)
    }

    fn counter(&self, key: &str) -> u64 {
        self.counters.get(key).copied().unwrap_or(0)
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() || args.iter().any(|a| a == "-h" || a == "--help") {
        usage();
        return ExitCode::from(if args.is_empty() { 2 } else { 0 });
    }

    let mut corpora = Vec::new();
    let mut report = PathBuf::from("docs/generated/NIF_TRANSLATION_AUDIT.md");
    let mut json_path = PathBuf::from("docs/generated/NIF_TRANSLATION_AUDIT.json");
    let mut find_detail = false;
    let mut find_uv = false;
    let mut find_color = false;
    let mut find_color_data = false;
    let mut find_slots = false;
    let mut find_effects = false;
    let mut find_lights = false;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--corpus" => {
                if i + 2 >= args.len() {
                    eprintln!("--corpus needs a label and a directory");
                    return ExitCode::from(2);
                }
                corpora.push(Corpus {
                    label: args[i + 1].clone(),
                    root: PathBuf::from(args[i + 2].replace('\\', "/")),
                });
                i += 3;
            }
            "--report" => {
                if i + 1 >= args.len() {
                    eprintln!("--report needs a path");
                    return ExitCode::from(2);
                }
                report = PathBuf::from(&args[i + 1]);
                i += 2;
            }
            "--json" => {
                if i + 1 >= args.len() {
                    eprintln!("--json needs a path");
                    return ExitCode::from(2);
                }
                json_path = PathBuf::from(&args[i + 1]);
                i += 2;
            }
            "--find-detail" => {
                find_detail = true;
                i += 1;
            }
            "--find-uv" => {
                find_uv = true;
                i += 1;
            }
            "--find-color" => {
                find_color = true;
                i += 1;
            }
            "--find-color-data" => {
                find_color_data = true;
                i += 1;
            }
            "--find-slots" => {
                find_slots = true;
                i += 1;
            }
            "--find-effects" => {
                find_effects = true;
                i += 1;
            }
            "--find-lights" => {
                find_lights = true;
                i += 1;
            }
            other => {
                eprintln!("unknown argument: {other}");
                usage();
                return ExitCode::from(2);
            }
        }
    }

    if corpora.is_empty() {
        eprintln!("at least one --corpus LABEL DIR is required");
        return ExitCode::from(2);
    }

    let mut results = Vec::new();
    let mut failed = false;
    for corpus in &corpora {
        match scan_corpus(
            corpus,
            find_detail,
            find_uv,
            find_color,
            find_color_data,
            find_slots,
            find_effects,
            find_lights,
        ) {
            Ok(result) => {
                if !result.failures.is_empty() {
                    failed = true;
                }
                results.push(result);
            }
            Err(error) => {
                eprintln!("scan {}: {error}", corpus.root.display());
                failed = true;
            }
        }
    }

    // Validate the manifest against the corpus inventory.
    let mut all_names: BTreeSet<String> = ALL_TYPES.iter().map(|s| s.to_string()).collect();
    for result in &results {
        for name in result.types.keys() {
            all_names.insert(name.clone());
        }
    }
    let mut manifest_errors = Vec::new();
    for name in &all_names {
        let Some(spec) = specs::spec(name) else {
            manifest_errors.push(format!("{name}: missing from the runtime manifest"));
            continue;
        };
        if spec.decode == Decode::Opaque && !ALL_TYPES.contains(&name.as_str()) {
            manifest_errors.push(format!("{name}: opaque type is not in the registry list"));
        }
        let instances: u64 = results.iter().map(|r| r.count(name)).sum();
        let opaque: u64 = results.iter().map(|r| r.opaque_for(name)).sum();
        if instances > 0 && spec.decode == Decode::Typed && opaque > 0 {
            manifest_errors.push(format!(
                "{name}: manifest says typed but the corpus contains {opaque} opaque block(s)"
            ));
        }
        if instances > 0 && spec.decode == Decode::Opaque && opaque == 0 {
            manifest_errors.push(format!(
                "{name}: manifest says opaque but no opaque block was found"
            ));
        }
        if (spec.eval > Stage::None || spec.apply > Stage::None)
            && (spec.evidence.is_empty() || spec.evidence == "-")
        {
            manifest_errors.push(format!(
                "{name}: evaluated/applied without a code evidence reference"
            ));
        }
        if spec.verify != Verify::None && spec.apply == Stage::None && spec.eval == Stage::None {
            manifest_errors.push(format!("{name}: verified without any runtime stage"));
        }
    }
    // Types in ALL_TYPES but with no spec are also manifest errors.
    for name in ALL_TYPES {
        if specs::spec(name).is_none() {
            manifest_errors.push(format!("{name}: missing spec entry"));
        }
    }
    if !manifest_errors.is_empty() {
        failed = true;
        eprintln!("manifest errors:");
        for error in &manifest_errors {
            eprintln!("  {error}");
        }
    }

    // Coverage gate: a type that is used in the corpus must be `full` or
    // `partial`; `none` needs a documented gate exception and `unknown`
    // always fails. Status comes from the shared capability table.
    let mut gate_errors = Vec::new();
    for name in &all_names {
        let instances: u64 = results.iter().map(|result| result.count(name)).sum();
        if instances == 0 {
            continue;
        }
        match fiesta_nif::capability::status_of(name) {
            None => gate_errors.push(format!("{name}: unknown type used in the corpus")),
            Some(fiesta_nif::CapabilityStatus::None) => {
                if let Some(reason) = fiesta_nif::capability::none_exception(name) {
                    println!("gate: {name} stays none: {reason}");
                } else {
                    gate_errors.push(format!(
                        "{name}: runtime stage none with no gate exception"
                    ));
                }
            }
            Some(_) => {}
        }
    }
    if !gate_errors.is_empty() {
        failed = true;
        eprintln!("coverage gate:");
        for error in &gate_errors {
            eprintln!("  {error}");
        }
    }

    if let Err(error) = write_markdown(&report, &results, &manifest_errors) {
        eprintln!("write {}: {error}", report.display());
        failed = true;
    }
    if let Err(error) = write_json(&json_path, &results, &manifest_errors) {
        eprintln!("write {}: {error}", json_path.display());
        failed = true;
    }

    println!("report: {}", report.display());
    println!("json:   {}", json_path.display());
    for result in &results {
        println!(
            "{}: files={} header={} body={} blocks={} types={} failures={}",
            result.label,
            result.files,
            result.header_ok,
            result.body_ok,
            result.blocks,
            result.types.len(),
            result.failures.len()
        );
        if find_detail {
            println!(
                "{}: detail controllers linear={} nonlinear={}",
                result.label, result.detail_linear, result.detail_nonlinear
            );
            for candidate in &result.detail_candidates {
                println!("  {candidate}");
            }
        }
        if find_uv {
            println!(
                "{}: uv shader_map={} authored_transform={}",
                result.label, result.uv_shader_map, result.uv_authored
            );
            for candidate in &result.uv_candidates {
                println!("  {candidate}");
            }
        }
        if find_color {
            println!(
                "{}: material_color diffuse={} emissive={} ambient={} specular={} other={}",
                result.label,
                result.color_diffuse,
                result.color_emissive,
                result.color_ambient,
                result.color_specular,
                result.color_other
            );
            for (source, count) in &result.color_sources {
                println!("  source {source}: {count}");
            }
            for candidate in &result.color_candidates {
                println!("  {candidate}");
            }
            for example in &result.color_data_examples {
                println!("  non-posdata {example}");
            }
        }
        if find_color_data {
            println!(
                "{}: color_data total={} modes={:?} refs={:?}",
                result.label,
                result.color_data_total,
                result.color_data_modes,
                result.color_data_refs
            );
            for example in &result.color_data_text_examples {
                println!("  {example}");
            }
        }
        if find_slots {
            println!("{}: texture slots", result.label);
            for (key, count) in &result.slot_counts {
                println!("  {key}: {count}");
            }
            for example in &result.slot_examples {
                println!("  {example}");
            }
        }
        if find_effects {
            println!("{}: texture effects", result.label);
            for (key, count) in &result.effect_counts {
                println!("  {key}: {count}");
            }
            for example in &result.effect_examples {
                println!("  {example}");
            }
        }
        if find_lights {
            println!("{}: lights", result.label);
            for (key, count) in &result.light_counts {
                println!("  {key}: {count}");
            }
            for example in &result.light_examples {
                println!("  {example}");
            }
        }
    }
    if failed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

fn usage() {
    eprintln!("nifaudit --corpus LABEL DIR [--corpus LABEL DIR ...]");
    eprintln!("         [--report docs/generated/NIF_TRANSLATION_AUDIT.md]");
    eprintln!("         [--json docs/generated/NIF_TRANSLATION_AUDIT.json]");
    eprintln!("         [--find-detail]");
    eprintln!("         [--find-uv]");
    eprintln!("         [--find-color]");
    eprintln!("         [--find-color-data]");
    eprintln!("         [--find-slots]");
    eprintln!("         [--find-effects]");
    eprintln!("         [--find-lights]");
    eprintln!();
    eprintln!("The audit joins exact block counts with the explicit runtime stage");
    eprintln!("manifest in src/specs.rs. Parsing a block is not treated as support.");
}

fn scan_corpus(
    corpus: &Corpus,
    find_detail: bool,
    find_uv: bool,
    find_color: bool,
    find_color_data: bool,
    find_slots: bool,
    find_effects: bool,
    find_lights: bool,
) -> Result<CorpusResult, String> {
    let mut files = Vec::new();
    collect_nifs(&corpus.root, &mut files)?;
    files.sort();

    let mut result = CorpusResult {
        label: corpus.label.clone(),
        root: corpus.root.clone(),
        files: files.len() as u64,
        ..Default::default()
    };

    for path in &files {
        let data = match fs::read(path) {
            Ok(data) => data,
            Err(error) => {
                result
                    .failures
                    .push(format!("read {}: {error}", path.display()));
                continue;
            }
        };
        let header = match fiesta_nif::parse_header(&data) {
            Ok(header) => header,
            Err(error) => {
                result
                    .failures
                    .push(format!("header {}: {error}", path.display()));
                continue;
            }
        };
        result.header_ok += 1;
        result.blocks += header.num_blocks as u64;

        let mut seen: HashSet<String> = HashSet::new();
        for index in 0..header.block_type_index.len() {
            let name = header
                .type_name(index)
                .unwrap_or("<bad-type-index>")
                .to_string();
            let count = result.types.entry(name.clone()).or_default();
            count.instances += 1;
            seen.insert(name);
        }
        for name in seen {
            result.types.entry(name).or_default().files += 1;
        }

        let (nif, audit) = match fiesta_nif::parse_with_audit(&data, &path.display().to_string()) {
            Ok(parsed) => parsed,
            Err(error) => {
                result
                    .failures
                    .push(format!("body {}: {error}", path.display()));
                continue;
            }
        };
        for (_, field) in &audit.documented_fields {
            *result.documented_fields.entry(field.clone()).or_default() += 1;
            result.documented_field_total += 1;
        }
        let reached = nif.reachable_blocks();
        let mut orphans = 0u64;
        for (index, reached) in reached.iter().enumerate() {
            if *reached {
                continue;
            }
            orphans += 1;
            let name = nif
                .header
                .type_name(index)
                .unwrap_or("<bad-type-index>")
                .to_string();
            *result.orphan_types.entry(name).or_default() += 1;
        }
        result.reachable_blocks += reached.len() as u64 - orphans;
        result.orphan_blocks += orphans;
        if nif
            .roots
            .iter()
            .all(|root| *root < 0 || *root as usize >= nif.blocks.len())
        {
            result.rootless_files += 1;
        }
        result.body_ok += 1;
        if nif.blocks.len() != header.num_blocks as usize {
            result.failures.push(format!(
                "{}: header says {} blocks, body has {}",
                path.display(),
                header.num_blocks,
                nif.blocks.len()
            ));
        }
        for (index, block) in nif.blocks.iter().enumerate() {
            let header_name = header.type_name(index).unwrap_or("<bad-type-index>");
            let body_name = block.type_name();
            if header_name != body_name && !is_known_alias(header_name, body_name) {
                *result
                    .aliases
                    .entry(format!("{header_name} -> {body_name}"))
                    .or_default() += 1;
            }
            if matches!(block, Block::Opaque(..)) {
                result.opaque_blocks += 1;
                if let Some(count) = result.types.get_mut(header_name) {
                    count.opaque += 1;
                }
            }
            if let Block::CollisionData(data) = block {
                let target = data.target.max(0) as usize;
                let target_name = header.type_name(target).unwrap_or("<bad-target>");
                let key = format!("collision.target.{target_name}");
                inc(&mut result.counters, &key);
                if data.bounding_volume.is_none() {
                    let key = format!("collision.no_volume.target.{target_name}");
                    inc(&mut result.counters, &key);
                }
            }
            scan_block(block, &mut result.counters);
        }
        if find_detail {
            let (linear, nonlinear) =
                find_detail_candidates(&nif, path, &mut result.detail_candidates);
            result.detail_linear += linear;
            result.detail_nonlinear += nonlinear;
        }
        if find_uv {
            let (shader_map, authored) = find_uv_candidates(&nif, path, &mut result.uv_candidates);
            result.uv_shader_map += shader_map;
            result.uv_authored += authored;
        }
        if find_color {
            let scan = find_color_candidates(&nif, path, &mut result.color_candidates);
            result.color_diffuse += scan.diffuse;
            result.color_emissive += scan.emissive;
            result.color_ambient += scan.ambient;
            result.color_specular += scan.specular;
            result.color_other += scan.other;
            for (key, count) in scan.sources {
                *result.color_sources.entry(key).or_default() += count;
            }
            for example in scan.data_examples {
                if result.color_data_examples.len() < 20 {
                    result.color_data_examples.push(example);
                }
            }
        }
        if find_color_data {
            result.color_data_total += find_color_data_candidates(
                &nif,
                path,
                &mut result.color_data_modes,
                &mut result.color_data_refs,
                &mut result.color_data_text_examples,
            );
        }
        if find_slots {
            find_slot_candidates(&nif, path, &mut result.slot_counts, &mut result.slot_examples);
        }
        if find_effects {
            find_effect_candidates(
                &nif,
                path,
                &mut result.effect_counts,
                &mut result.effect_examples,
            );
        }
        if find_lights {
            find_light_candidates(
                &nif,
                path,
                &mut result.light_counts,
                &mut result.light_examples,
            );
        }
    }

    Ok(result)
}

fn is_known_alias(header: &str, body: &str) -> bool {
    matches!(
        (header, body),
        ("NiSourceCubeMap", "NiSourceTexture")
            | ("NiBoolTimelineInterpolator", "NiBoolInterpolator")
            | ("NiMeshParticleSystem", "NiParticleSystem")
            | ("NiMeshPSysData", "NiPSysData")
    )
}

fn collect_nifs(root: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    if !root.is_dir() {
        return Err(format!("not a directory: {}", root.display()));
    }
    let entries = fs::read_dir(root).map_err(|e| format!("read {}: {e}", root.display()))?;
    for entry in entries {
        let entry = entry.map_err(|e| format!("read dir {}: {e}", root.display()))?;
        let path = entry.path();
        if path.is_dir() {
            collect_nifs(&path, out)?;
        } else if path
            .extension()
            .and_then(|extension| extension.to_str())
            .is_some_and(|extension| extension.eq_ignore_ascii_case("nif"))
        {
            out.push(path);
        }
    }
    Ok(())
}

fn block_ref(nif: &fiesta_nif::Nif, index: i32) -> Option<&Block> {
    if index < 0 {
        None
    } else {
        nif.blocks.get(index as usize)
    }
}

fn find_light_candidates(
    nif: &fiesta_nif::Nif,
    path: &Path,
    counts: &mut BTreeMap<String, u64>,
    examples: &mut Vec<String>,
) {
    for block in &nif.blocks {
        let (kind, light, attenuation, cutoff, exponent) = match block {
            Block::AmbientLight(light) => ("NiAmbientLight", light, None, None, None),
            Block::DirectionalLight(light) => ("NiDirectionalLight", light, None, None, None),
            Block::PointLight(light) => (
                "NiPointLight",
                &light.light,
                Some((light.constant_attenuation, light.linear_attenuation, light.quadratic_attenuation)),
                None,
                None,
            ),
            Block::SpotLight(light) => (
                "NiSpotLight",
                &light.point.light,
                Some((
                    light.point.constant_attenuation,
                    light.point.linear_attenuation,
                    light.point.quadratic_attenuation,
                )),
                Some(light.cutoff_angle),
                Some(light.exponent),
            ),
            _ => continue,
        };
        inc(counts, "light.total");
        inc(counts, &format!("light.{kind}"));
        inc(
            counts,
            &format!("light.dimmer.{:.3}", light.dimmer),
        );
        inc(
            counts,
            &format!("light.switch_state.{}", light.effect.switch_state),
        );
        inc(
            counts,
            &format!("light.affected.{}", light.effect.affected_nodes.len()),
        );
        inc(
            counts,
            &format!(
                "light.specular.{:.3},{:.3},{:.3}",
                light.specular.r, light.specular.g, light.specular.b
            ),
        );
        inc(
            counts,
            &format!(
                "light.{kind}.specular.{:.3},{:.3},{:.3}",
                light.specular.r, light.specular.g, light.specular.b
            ),
        );
        inc(
            counts,
            &format!(
                "light.{kind}.diffuse.{:.3},{:.3},{:.3}",
                light.diffuse.r, light.diffuse.g, light.diffuse.b
            ),
        );
        if let Some((constant, linear, quadratic)) = attenuation {
            inc(
                counts,
                &format!("light.attenuation.{constant:.3},{linear:.3},{quadratic:.3}"),
            );
        }
        if let Some(cutoff) = cutoff {
            inc(counts, &format!("light.cutoff.{cutoff:.3}"));
        }
        if let Some(exponent) = exponent {
            inc(counts, &format!("light.exponent.{exponent:.3}"));
        }
        let tag = format!("{kind} attenuation={attenuation:?}");
        if examples.len() < 24 && !examples.iter().any(|example| example.contains(&tag)) {
            examples.push(format!(
                "{} :: {tag} dimmer={:.3} cutoff={cutoff:?} exponent={exponent:?} switch={} affected={} diffuse=({:.3},{:.3},{:.3})",
                path.display(),
                light.dimmer,
                light.effect.switch_state,
                light.effect.affected_nodes.len(),
                light.diffuse.r,
                light.diffuse.g,
                light.diffuse.b,
            ));
        }
    }
}

fn find_effect_candidates(
    nif: &fiesta_nif::Nif,
    path: &Path,
    counts: &mut BTreeMap<String, u64>,
    examples: &mut Vec<String>,
) {
    for block in &nif.blocks {
        let Block::TextureEffect(effect) = block else {
            continue;
        };
        inc(counts, "texture_effect.total");
        inc(
            counts,
            &format!("texture_effect.coord_gen.{}", effect.coord_gen),
        );
        inc(
            counts,
            &format!("texture_effect.texture_type.{}", effect.texture_type),
        );
        inc(
            counts,
            &format!("texture_effect.filtering.{}", effect.filtering),
        );
        inc(
            counts,
            &format!("texture_effect.clamping.{}", effect.clamping),
        );
        inc(
            counts,
            &format!("texture_effect.plane.{}", effect.enable_plane),
        );
        let affected = effect.effect.affected_nodes.len();
        inc(
            counts,
            &format!(
                "texture_effect.affected.{}",
                if affected == 0 {
                    "0".to_string()
                } else if affected == 1 {
                    "1".to_string()
                } else {
                    "2+".to_string()
                }
            ),
        );
        let (source, loadable) = match block_ref(nif, effect.source_texture) {
            Some(Block::SourceTexture(source)) => {
                let loadable = (source.use_external == 1 && !source.file_name.is_empty())
                    || (source.use_external != 1 && source.pixel_data >= 0);
                (source.file_name.clone(), loadable)
            }
            _ => ("?".to_string(), false),
        };
        inc(
            counts,
            if loadable {
                "texture_effect.source.loadable"
            } else {
                "texture_effect.source.missing"
            },
        );
        let tag = format!("coord={} type={}", effect.coord_gen, effect.texture_type);
        if examples.len() < 24 && !examples.iter().any(|example| example.contains(&tag)) {
            examples.push(format!(
                "{} :: {tag} filter={} clamp={} plane={} affected={} source={source} name={:?}",
                path.display(),
                effect.filtering,
                effect.clamping,
                effect.enable_plane,
                affected,
                effect.effect.av.base.name,
            ));
        }
    }
}

fn find_slot_candidates(
    nif: &fiesta_nif::Nif,
    path: &Path,
    counts: &mut BTreeMap<String, u64>,
    examples: &mut Vec<String>,
) {
    for block in &nif.blocks {
        let Block::Texturing(texturing) = block else {
            continue;
        };
        inc(counts, "texture_slots.total");
        let slots = [
            ("base", texturing.base_texture.as_ref()),
            ("dark", texturing.dark_texture.as_ref()),
            ("detail", texturing.detail_texture.as_ref()),
            ("gloss", texturing.gloss_texture.as_ref()),
            ("glow", texturing.glow_texture.as_ref()),
            ("bump", texturing.bump_texture.as_ref()),
        ];
        for (name, desc) in slots {
            let Some(desc) = desc else {
                continue;
            };
            let loadable = desc_loadable(nif, desc);
            let source = desc_source_name(nif, desc);
            inc(counts, &format!("texture_slots.{name}"));
            let load_key = if loadable {
                format!("texture_slots.{name}.loadable")
            } else {
                format!("texture_slots.{name}.missing")
            };
            inc(counts, &load_key);
            inc(counts, &format!("texture_slots.{name}.uv{}", desc.uv_set));
            inc(
                counts,
                &format!("texture_slots.{name}.clamp{}", desc.clamp_mode),
            );
            inc(
                counts,
                &format!("texture_slots.{name}.filter{}", desc.filter_mode),
            );
            if desc.has_transform {
                inc(counts, &format!("texture_slots.{name}.transform"));
            }
            let tag = format!(" :: {name}=");
            if examples.len() < 48
                && name != "base"
                && name != "detail"
                && !examples.iter().any(|example| example.contains(&tag))
            {
                examples.push(format!(
                    "{} :: {name}={source} uv{} clamp{} filter{} transform={} loadable={loadable}",
                    path.display(),
                    desc.uv_set,
                    desc.clamp_mode,
                    desc.filter_mode,
                    desc.has_transform,
                ));
            }
        }
        for (index, decal) in texturing.decal_textures.iter().enumerate().take(4) {
            let Some(desc) = decal else {
                continue;
            };
            let loadable = desc_loadable(nif, desc);
            let name = format!("decal{index}");
            let source = desc_source_name(nif, desc);
            inc(counts, "texture_slots.decal");
            inc(counts, &format!("texture_slots.{name}"));
            let load_key = if loadable {
                format!("texture_slots.{name}.loadable")
            } else {
                format!("texture_slots.{name}.missing")
            };
            inc(counts, &load_key);
            inc(counts, &format!("texture_slots.{name}.uv{}", desc.uv_set));
            if desc.has_transform {
                inc(counts, &format!("texture_slots.{name}.transform"));
            }
            let tag = format!(" :: {name}=");
            if examples.len() < 48 && !examples.iter().any(|example| example.contains(&tag)) {
                examples.push(format!(
                    "{} :: {name}={source} uv{} transform={} loadable={loadable}",
                    path.display(),
                    desc.uv_set,
                    desc.has_transform,
                ));
            }
        }
        for shader in &texturing.shader_textures {
            inc(counts, "texture_slots.shader");
            inc(
                counts,
                &format!("texture_slots.shader.map_id.{}", shader.map_id),
            );
            let Some(desc) = &shader.texture else {
                continue;
            };
            let loadable = desc_loadable(nif, desc);
            let source = desc_source_name(nif, desc);
            inc(counts, &format!("texture_slots.shader.uv{}", desc.uv_set));
            inc(
                counts,
                if loadable {
                    "texture_slots.shader.loadable"
                } else {
                    "texture_slots.shader.missing"
                },
            );
            let tag = format!(" :: shader map_id={} ", shader.map_id);
            if examples.len() < 48 && !examples.iter().any(|example| example.contains(&tag)) {
                examples.push(format!(
                    "{} :: shader map_id={} {source} uv{} transform={} loadable={loadable}",
                    path.display(),
                    shader.map_id,
                    desc.uv_set,
                    desc.has_transform,
                ));
            }
        }
        let base = texturing.base_texture.is_some();
        let shader = !texturing.shader_textures.is_empty();
        if base {
            inc(counts, "texture_slots.combo.base");
        }
        if shader {
            inc(counts, "texture_slots.combo.shader");
        }
        match (base, shader) {
            (true, true) => inc(counts, "texture_slots.combo.base+shader"),
            (false, true) => inc(counts, "texture_slots.combo.shader_only"),
            _ => {}
        }
        for (name, present) in [
            ("dark", texturing.dark_texture.is_some()),
            ("detail", texturing.detail_texture.is_some()),
            ("gloss", texturing.gloss_texture.is_some()),
            ("glow", texturing.glow_texture.is_some()),
            ("bump", texturing.bump_texture.is_some()),
            ("decal", texturing.decal_textures.iter().any(Option::is_some)),
        ] {
            if present {
                inc(counts, &format!("texture_slots.combo.base+{name}"));
            }
        }
        inc(
            counts,
            &format!("texture_slots.apply_mode.{}", texturing.apply_mode),
        );
    }
}

fn desc_loadable(nif: &fiesta_nif::Nif, desc: &fiesta_nif::TexDesc) -> bool {
    match block_ref(nif, desc.source) {
        Some(Block::SourceTexture(source)) => {
            (source.use_external == 1 && !source.file_name.is_empty())
                || (source.use_external != 1 && source.pixel_data >= 0)
        }
        _ => false,
    }
}

fn desc_source_name(nif: &fiesta_nif::Nif, desc: &fiesta_nif::TexDesc) -> String {
    match block_ref(nif, desc.source) {
        Some(Block::SourceTexture(source)) => source.file_name.clone(),
        _ => "?".to_string(),
    }
}

fn find_detail_candidates(nif: &fiesta_nif::Nif, path: &Path, out: &mut Vec<String>) -> (u64, u64) {
    let mut linear = 0u64;
    let mut nonlinear = 0u64;
    for (texturing_index, block) in nif.blocks.iter().enumerate() {
        let Block::Texturing(texturing) = block else {
            continue;
        };
        let Some(detail) = &texturing.detail_texture else {
            continue;
        };
        let detail_name = match block_ref(nif, detail.source) {
            Some(Block::SourceTexture(source)) => source.file_name.clone(),
            _ => "?".to_string(),
        };
        for (controller_index, block) in nif.blocks.iter().enumerate() {
            let Block::TextureTransformController(controller) = block else {
                continue;
            };
            if controller.base.target != texturing_index as i32 {
                continue;
            }
            let (keys, tangents, tbc, key_text, curve_delta) =
                match block_ref(nif, controller.interpolator) {
                    Some(Block::FloatInterpolator(interpolator)) => {
                        match block_ref(nif, interpolator.data) {
                            Some(Block::FloatData(data)) => {
                                let tangents = data
                                    .keys
                                    .iter()
                                    .filter(|key| key.forward.is_some() || key.backward.is_some())
                                    .count();
                                let tbc = data.keys.iter().filter(|key| key.tbc.is_some()).count();
                                let key_text = if data.keys.len() <= 8 {
                                    data.keys
                                        .iter()
                                        .map(|key| {
                                            let mut text =
                                                format!("{:.3}={:.4}", key.time, key.value);
                                            if let Some((t, c, b)) = key.tbc {
                                                text.push_str(&format!(
                                                    "{{tbc:{t:.3},{c:.3},{b:.3}}}"
                                                ));
                                            }
                                            if let Some(forward) = key.forward {
                                                text.push_str(&format!("{{f:{forward:.3}}}"));
                                            }
                                            if let Some(backward) = key.backward {
                                                text.push_str(&format!("{{b:{backward:.3}}}"));
                                            }
                                            text
                                        })
                                        .collect::<Vec<_>>()
                                        .join(" ")
                                } else {
                                    String::new()
                                };
                                let curve_delta = bezier_nonlinearity(&data.keys);
                                (data.keys.len(), tangents, tbc, key_text, curve_delta)
                            }
                            _ => (0, 0, 0, String::new(), 0.0),
                        }
                    }
                    _ => (0, 0, 0, String::new(), 0.0),
                };
            let is_nonlinear = curve_delta > 1.0e-4;
            if is_nonlinear {
                nonlinear += 1;
            } else {
                linear += 1;
            }
            if is_nonlinear && controller.texture_slot == 2 && out.len() < 200 {
                out.push(format!(
                    "{} :: texturing[{}] detail={:?} uv={} controller[{}] interp={} slot={} op={} keys={} tangents={} tbc={} curve_delta={:.6} start={:.3} stop={:.3} freq={:.3} flags=0x{:04X} keys=[{}]",
                    path.display(),
                    texturing_index,
                    detail_name,
                    detail.uv_set,
                    controller_index,
                    controller.interpolator,
                    controller.texture_slot,
                    controller.operation,
                    keys,
                    tangents,
                    tbc,
                    curve_delta,
                    controller.base.start_time,
                    controller.base.stop_time,
                    controller.base.frequency,
                    controller.base.flags,
                    key_text
                ));
            }
        }
    }
    (linear, nonlinear)
}

fn desc_text(desc: &Option<fiesta_nif::TexDesc>) -> String {
    match desc {
        Some(desc) if desc.has_transform => format!(
            "t=({:.3},{:.3}) s=({:.3},{:.3}) r={:.3} c=({:.3},{:.3}) method={}",
            desc.translation.0,
            desc.translation.1,
            desc.scale.0,
            desc.scale.1,
            desc.rotation,
            desc.center.0,
            desc.center.1,
            desc.transform_method
        ),
        _ => "-".to_string(),
    }
}

fn find_color_data_candidates(
    nif: &fiesta_nif::Nif,
    path: &Path,
    modes: &mut BTreeMap<u32, u64>,
    refs: &mut BTreeMap<String, u64>,
    examples: &mut Vec<String>,
) -> u64 {
    let mut referencers: BTreeMap<usize, Vec<&'static str>> = BTreeMap::new();
    for block in &nif.blocks {
        if let Block::PSysColorModifier(modifier) = block {
            if modifier.data >= 0 {
                referencers
                    .entry(modifier.data as usize)
                    .or_default()
                    .push("NiPSysColorModifier");
            }
        }
    }

    let mut total = 0u64;
    for (index, block) in nif.blocks.iter().enumerate() {
        let Block::ColorData(data) = block else {
            continue;
        };
        total += 1;
        *modes.entry(data.interpolation).or_default() += 1;
        let owners = referencers
            .get(&index)
            .cloned()
            .unwrap_or_else(|| vec!["unreferenced"]);
        for owner in &owners {
            *refs.entry((*owner).to_string()).or_default() += 1;
        }
        if examples.len() < 20 && (data.interpolation != 5 || examples.len() < 5) {
            let keys = data
                .keys
                .iter()
                .take(6)
                .map(|key| {
                    format!(
                        "{:.3}=({:.3},{:.3},{:.3},{:.3})",
                        key.time, key.value.r, key.value.g, key.value.b, key.value.a
                    )
                })
                .collect::<Vec<_>>()
                .join(" ");
            examples.push(format!(
                "{} :: color_data[{}] mode={} keys={} refs={:?} [{}]",
                path.display(),
                index,
                data.interpolation,
                data.keys.len(),
                owners,
                keys
            ));
        }
    }
    total
}

#[derive(Default)]
struct ColorScan {
    diffuse: u64,
    emissive: u64,
    ambient: u64,
    specular: u64,
    other: u64,
    sources: BTreeMap<String, u64>,
    data_examples: Vec<String>,
}

fn find_color_candidates(
    nif: &fiesta_nif::Nif,
    path: &Path,
    out: &mut Vec<String>,
) -> ColorScan {
    let mut scan = ColorScan::default();
    for (controller_index, block) in nif.blocks.iter().enumerate() {
        let Block::MaterialColorController(controller) = block else {
            continue;
        };
        if controller.base.target < 0 {
            continue;
        }
        let target = controller.base.target as usize;
        let target_type = nif
            .blocks
            .get(target)
            .map(Block::type_name)
            .unwrap_or("?");
        let (material, material_alpha) = match nif.blocks.get(target) {
            Some(Block::Material(material)) => (material.base.name.clone(), material.alpha),
            _ => ("?".to_string(), 0.0),
        };
        let interpolator = block_ref(nif, controller.interpolator);
        let interpolator_type = if controller.interpolator < 0 {
            "none"
        } else {
            interpolator.map(Block::type_name).unwrap_or("missing")
        };
        let data_ref = match interpolator {
            Some(Block::Point3Interpolator(interpolator)) => Some(interpolator.data),
            _ => None,
        };
        let data = data_ref.and_then(|index| block_ref(nif, index));
        let data_type = match data_ref {
            Some(index) if index < 0 => "none",
            Some(_) => data.map(Block::type_name).unwrap_or("missing"),
            None => "none",
        };
        let (keys, interpolation, values) = match data {
            Some(Block::PosData(data)) => {
                let values = data
                    .keys
                    .iter()
                    .take(8)
                    .map(|key| {
                        format!(
                            "{:.3}=({:.3},{:.3},{:.3})",
                            key.time, key.value.x, key.value.y, key.value.z
                        )
                    })
                    .collect::<Vec<_>>()
                    .join(" ");
                (data.keys.len(), data.interpolation, values)
            }
            _ => (0, 0, String::new()),
        };
        let field = controller.target_color & 0x0007;
        match field {
            0 => scan.ambient += 1,
            1 => scan.diffuse += 1,
            2 => scan.specular += 1,
            3 => scan.emissive += 1,
            _ => scan.other += 1,
        }
        *scan
            .sources
            .entry(format!(
                "field={field} interpolator={interpolator_type} data={data_type} target={target_type}"
            ))
            .or_default() += 1;
        if !matches!(data, Some(Block::PosData(_))) && scan.data_examples.len() < 20 {
            scan.data_examples.push(format!(
                "{} :: controller[{}] target[{}]={:?} field={} interpolator={} data={}",
                path.display(),
                controller_index,
                target,
                material,
                field,
                interpolator_type,
                data_type
            ));
        }
        if field == 1 && out.len() < 20 {
            out.push(format!(
                "{} :: controller[{}] target[{}]={:?} alpha={:.2} field=1 source={}/{} key_mode={} keys={} [{}]",
                path.display(),
                controller_index,
                target,
                material,
                material_alpha,
                interpolator_type,
                data_type,
                interpolation,
                keys,
                values
            ));
        }
    }
    scan
}

fn find_uv_candidates(nif: &fiesta_nif::Nif, path: &Path, out: &mut Vec<String>) -> (u64, u64) {
    let mut shader_map = 0u64;
    let mut authored = 0u64;
    for (texturing_index, block) in nif.blocks.iter().enumerate() {
        let Block::Texturing(texturing) = block else {
            continue;
        };
        let base_has = texturing
            .base_texture
            .as_ref()
            .is_some_and(|desc| desc.has_transform);
        let detail_has = texturing
            .detail_texture
            .as_ref()
            .is_some_and(|desc| desc.has_transform);
        if base_has || detail_has {
            authored += 1;
            if out.len() < 200 {
                out.push(format!(
                    "{} :: texturing[{}] base={} detail={}",
                    path.display(),
                    texturing_index,
                    desc_text(&texturing.base_texture),
                    desc_text(&texturing.detail_texture)
                ));
            }
        }
        for (controller_index, block) in nif.blocks.iter().enumerate() {
            let Block::TextureTransformController(controller) = block else {
                continue;
            };
            if controller.base.target != texturing_index as i32 {
                continue;
            }
            if controller.shader_map {
                shader_map += 1;
                out.push(format!(
                    "{} :: texturing[{}] controller[{}] SHADER_MAP slot={} op={}",
                    path.display(),
                    texturing_index,
                    controller_index,
                    controller.texture_slot,
                    controller.operation
                ));
            } else if (controller.texture_slot == 0 && base_has)
                || (controller.texture_slot == 2 && detail_has)
            {
                if out.len() < 200 {
                    out.push(format!(
                        "{} :: texturing[{}] controller[{}] ANIMATED_AUTHORED slot={} op={}",
                        path.display(),
                        texturing_index,
                        controller_index,
                        controller.texture_slot,
                        controller.operation
                    ));
                }
            }
        }
    }
    (shader_map, authored)
}

/// Max deviation between the authored Gamebryo Bezier segment and a linear
/// segment at quarter/mid/three-quarter times. `forward` is the in-tangent,
/// `backward` the out-tangent (`NiBezFloatKey::LoadBinary` order); Gamebryo's
/// `NiInterpScalar::Bezier` uses the out-tangent of key0 and in-tangent of
/// key1.
fn bezier_nonlinearity(keys: &[fiesta_nif::FloatKey]) -> f32 {
    let mut max = 0.0f32;
    for pair in keys.windows(2) {
        let (Some(dp), Some(dq)) = (pair[0].backward, pair[1].forward) else {
            continue;
        };
        let p = pair[0].value;
        let q = pair[1].value;
        for time in [0.25f32, 0.5, 0.75] {
            let bezier = bezier_value(p, dp, q, dq, time);
            let linear = p + (q - p) * time;
            max = max.max((bezier - linear).abs());
        }
    }
    max
}

fn bezier_value(p: f32, dp: f32, q: f32, dq: f32, time: f32) -> f32 {
    let a = 3.0 * (q - p) - (dq + 2.0 * dp);
    let b = dp + dq - 2.0 * (q - p);
    p + (dp + (a + b * time) * time) * time
}

fn inc(counters: &mut BTreeMap<String, u64>, key: &str) {
    *counters.entry(key.to_string()).or_default() += 1;
}

fn add(counters: &mut BTreeMap<String, u64>, key: &str, value: u64) {
    *counters.entry(key.to_string()).or_default() += value;
}

fn scan_block(block: &Block, counters: &mut BTreeMap<String, u64>) {
    match block {
        Block::TriShape(geom) | Block::TriStrips(geom) => {
            inc(counters, "geometry.total");
            if geom.skin >= 0 {
                inc(counters, "geometry.skinned");
            }
            if geom.shader.is_some() {
                inc(counters, "geometry.shader");
            }
        }
        Block::Material(material) => {
            inc(counters, "material.total");
            let specular_white = material.specular.r > 0.999
                && material.specular.g > 0.999
                && material.specular.b > 0.999;
            if !specular_white {
                inc(counters, "material.specular_nonwhite");
            }
            if (material.glossiness - 10.0).abs() > 0.001 {
                inc(counters, "material.gloss_not_10");
            }
            if material.emissive.r > 0.001
                || material.emissive.g > 0.001
                || material.emissive.b > 0.001
            {
                inc(counters, "material.emissive_nonzero");
            }
            if material.alpha < 0.999 {
                inc(counters, "material.alpha_lt_1");
            }
        }
        Block::Texturing(texturing) => {
            inc(counters, "texturing.total");
            if texturing.base_texture.is_some() {
                inc(counters, "texturing.base");
            }
            if texturing.dark_texture.is_some() {
                inc(counters, "texturing.dark");
            }
            if texturing.detail_texture.is_some() {
                inc(counters, "texturing.detail");
            }
            if texturing.gloss_texture.is_some() {
                inc(counters, "texturing.gloss");
            }
            if texturing.glow_texture.is_some() {
                inc(counters, "texturing.glow");
            }
            if texturing.bump_texture.is_some() {
                inc(counters, "texturing.bump");
            }
            let decals = texturing
                .decal_textures
                .iter()
                .filter(|desc| desc.is_some())
                .count() as u64;
            if decals > 0 {
                inc(counters, "texturing.decal");
                add(counters, "texturing.decal_slots", decals);
            }
            if !texturing.shader_textures.is_empty() {
                inc(counters, "texturing.shader");
                add(
                    counters,
                    "texturing.shader_maps",
                    texturing.shader_textures.len() as u64,
                );
            }
            inc(
                counters,
                &format!("texturing.apply_mode.{}", texturing.apply_mode),
            );
        }
        Block::Alpha(alpha) => {
            inc(counters, "alpha.total");
            if alpha.flags & 0x0001 != 0 {
                inc(counters, "alpha.blend_bit");
            }
            if alpha.flags & 0x0200 != 0 {
                inc(counters, "alpha.test_bit");
            }
            if alpha.threshold != 0 {
                inc(counters, "alpha.threshold_nonzero");
            }
            let src = (alpha.flags >> 1) & 0x000F;
            let dst = (alpha.flags >> 5) & 0x000F;
            let function = (alpha.flags >> 10) & 0x0007;
            inc(counters, &format!("alpha.src.{src}"));
            inc(counters, &format!("alpha.dst.{dst}"));
            inc(counters, &format!("alpha.test_function.{function}"));
            inc(counters, &format!("alpha.threshold.{}", alpha.threshold));
        }
        Block::VertexColor(vertex) => {
            inc(counters, "vertex_color.total");
            inc(
                counters,
                &format!("vertex_color.vertex_mode.{}", vertex.vertex_mode),
            );
            inc(
                counters,
                &format!("vertex_color.lighting_mode.{}", vertex.lighting_mode),
            );
        }
        Block::ZBuffer(zbuffer) => {
            inc(counters, "zbuffer.total");
            inc(counters, &format!("zbuffer.flags.0x{:04X}", zbuffer.flags));
        }
        Block::Stencil(stencil) => {
            inc(counters, "stencil.total");
            if stencil.enabled != 0 {
                inc(counters, "stencil.enabled");
            }
        }
        Block::Dither(dither) => {
            inc(counters, "dither.total");
            inc(counters, &format!("dither.flags.0x{:04X}", dither.flags));
        }
        Block::Fog(fog) => {
            inc(counters, "fog.total");
            inc(counters, &format!("fog.flags.0x{:04X}", fog.flags));
        }
        Block::Specular(specular) => {
            inc(counters, "specular.total");
            inc(
                counters,
                &format!("specular.flags.0x{:04X}", specular.flags),
            );
        }
        Block::Shade(shade) => {
            inc(counters, "shade.total");
            inc(counters, &format!("shade.flags.0x{:04X}", shade.flags));
        }
        Block::TextureEffect(effect) => {
            inc(counters, "texture_effect.total");
            inc(
                counters,
                &format!("texture_effect.coord_gen.{}", effect.coord_gen),
            );
            inc(
                counters,
                &format!("texture_effect.texture_type.{}", effect.texture_type),
            );
        }
        Block::TransformData(data) => {
            inc(counters, "keyframe.total");
            inc(
                counters,
                &format!("keyframe.rotation_type.{}", data.rotation_type),
            );
            inc(
                counters,
                &format!("keyframe.translation_type.{}", data.translation_type),
            );
            inc(
                counters,
                &format!("keyframe.scale_type.{}", data.scale_type),
            );
            for kind in data.xyz_rotation_types {
                inc(counters, &format!("keyframe.xyz_type.{kind}"));
            }
            add(
                counters,
                "keyframe.quat_keys",
                data.quaternion_keys.len() as u64,
            );
            add(
                counters,
                "keyframe.xyz_rotations",
                data.xyz_rotations.len() as u64,
            );
            add(
                counters,
                "keyframe.translation_keys",
                data.translations.len() as u64,
            );
            add(counters, "keyframe.scale_keys", data.scales.len() as u64);
            let mut tbc = 0u64;
            let mut tangents = 0u64;
            for key in &data.translations {
                if key.tbc.is_some() {
                    tbc += 1;
                }
                if key.forward.is_some() || key.backward.is_some() {
                    tangents += 1;
                }
            }
            for key in &data.quaternion_keys {
                if key.tbc.is_some() {
                    tbc += 1;
                }
            }
            for key in &data.scales {
                if key.tbc.is_some() {
                    tbc += 1;
                }
                if key.forward.is_some() || key.backward.is_some() {
                    tangents += 1;
                }
            }
            for channel in &data.xyz_rotations {
                for key in channel {
                    if key.tbc.is_some() {
                        tbc += 1;
                    }
                    if key.forward.is_some() || key.backward.is_some() {
                        tangents += 1;
                    }
                }
            }
            add(counters, "keyframe.tbc_keys", tbc);
            add(counters, "keyframe.forward_backward_keys", tangents);
        }
        Block::FloatData(data) => {
            inc(counters, "float_data.total");
            add(counters, "float_data.keys", data.keys.len() as u64);
            let tbc = data.keys.iter().filter(|key| key.tbc.is_some()).count() as u64;
            let tangents = data
                .keys
                .iter()
                .filter(|key| key.forward.is_some() || key.backward.is_some())
                .count() as u64;
            add(counters, "float_data.tbc_keys", tbc);
            add(counters, "float_data.forward_backward_keys", tangents);
        }
        Block::PosData(data) => {
            inc(counters, "pos_data.total");
            add(counters, "pos_data.keys", data.keys.len() as u64);
            let tbc = data.keys.iter().filter(|key| key.tbc.is_some()).count() as u64;
            let tangents = data
                .keys
                .iter()
                .filter(|key| key.forward.is_some() || key.backward.is_some())
                .count() as u64;
            add(counters, "pos_data.tbc_keys", tbc);
            add(counters, "pos_data.forward_backward_keys", tangents);
        }
        Block::ColorData(data) => {
            inc(counters, "color_data.total");
            add(counters, "color_data.keys", data.keys.len() as u64);
            let tbc = data.keys.iter().filter(|key| key.tbc.is_some()).count() as u64;
            let tangents = data
                .keys
                .iter()
                .filter(|key| key.forward.is_some() || key.backward.is_some())
                .count() as u64;
            add(counters, "color_data.tbc_keys", tbc);
            add(counters, "color_data.forward_backward_keys", tangents);
        }
        Block::LookAtInterpolator(look_at) => {
            inc(counters, "look_at.total");
            inc(counters, &format!("look_at.flags.0x{:04X}", look_at.flags));
            if look_at.look_at >= 0 {
                inc(counters, "look_at.has_target");
            }
        }
        Block::PathInterpolator(path) => {
            inc(counters, "path.total");
            inc(counters, &format!("path.follow_axis.{}", path.follow_axis));
            inc(counters, &format!("path.bank_dir.{}", path.bank_dir));
        }
        Block::TextureTransformController(controller) => {
            inc(counters, "texture_transform.total");
            inc(
                counters,
                &format!("texture_transform.slot.{}", controller.texture_slot),
            );
            inc(
                counters,
                &format!("texture_transform.operation.{}", controller.operation),
            );
            if controller.shader_map {
                inc(counters, "texture_transform.shader_map");
            }
        }
        Block::FlipController(controller) => {
            inc(counters, "flip.total");
            add(counters, "flip.sources", controller.sources.len() as u64);
        }
        Block::MaterialColorController(controller) => {
            inc(counters, "material_color.total");
            inc(
                counters,
                &format!("material_color.target.{}", controller.target_color),
            );
        }
        Block::ControllerManager(manager) => {
            inc(counters, "controller.manager");
            add(
                counters,
                "controller.manager.sequences",
                manager.sequences.len() as u64,
            );
            if manager.cumulative {
                inc(counters, "controller.manager.cumulative");
            }
        }
        Block::ControllerSequence(sequence) => {
            inc(counters, "controller.sequence");
            add(
                counters,
                "controller.sequence.controlled_blocks",
                sequence.controlled_blocks.len() as u64,
            );
            if !sequence.accum_root_name.is_empty() {
                inc(counters, "controller.sequence.accum_root");
            }
        }
        Block::BoneLodController(controller) => {
            inc(counters, "bone_lod.total");
            add(counters, "bone_lod.lods", controller.num_lods as u64);
            add(
                counters,
                "bone_lod.node_groups",
                controller.num_node_groups as u64,
            );
        }
        Block::ParticleSystem(system) => {
            inc(counters, "particle.system");
            if system.world_space != 0 {
                inc(counters, "particle.world_space");
            }
            add(
                counters,
                "particle.modifiers",
                system.modifiers.len() as u64,
            );
            for &modifier in &system.modifiers {
                if modifier >= 0 {
                    // Type names are collected by the main pass; this counter
                    // records how many systems reference each modifier family.
                }
            }
        }
        Block::PSysData(data) => {
            inc(counters, "particle.data");
            add(
                counters,
                "particle.data.seeds",
                data.geom.vertices.len() as u64,
            );
            if data.has_rotations {
                inc(counters, "particle.data.rotations");
            }
            if data.has_rotation_angles {
                inc(counters, "particle.data.rotation_angles");
            }
            if data.has_rotation_axes {
                inc(counters, "particle.data.rotation_axes");
            }
            if data.has_rotation_speeds {
                inc(counters, "particle.data.rotation_speeds");
            }
        }
        Block::PSysUpdateCtlr(controller) => {
            inc(counters, "psys_update.total");
            if (controller.stop_time - controller.start_time).abs() > 1.0e-6 {
                inc(counters, "psys_update.start_ne_stop");
            }
            if controller.start_time > 0.0 {
                inc(counters, "psys_update.start_positive");
            }
            if controller.stop_time > 0.0 {
                inc(counters, "psys_update.stop_positive");
            }
        }
        Block::SkinPartition(partition) => {
            inc(counters, "skin.partition");
            add(
                counters,
                "skin.partition.parts",
                partition.partitions.len() as u64,
            );
        }
        Block::LodNode(node) => {
            inc(counters, "lod.node");
            add(counters, "lod.children", node.node.children.len() as u64);
        }
        Block::RangeLodData(data) => {
            inc(counters, "lod.range");
            add(counters, "lod.levels", data.levels.len() as u64);
        }
        Block::SourceTexture(texture) => {
            inc(counters, "source_texture.total");
            if texture.use_external != 0 {
                inc(counters, "source_texture.external");
            } else {
                inc(counters, "source_texture.internal");
            }
        }
        Block::Camera(camera) => {
            inc(counters, "camera.total");
            inc(counters, &format!("camera.flags.{}", camera.flags));
            inc(
                counters,
                &format!("camera.orthographic.{}", camera.orthographic as u8),
            );
            inc(
                counters,
                &format!(
                    "camera.viewport.{:.3},{:.3},{:.3},{:.3}",
                    camera.viewport[0],
                    camera.viewport[1],
                    camera.viewport[2],
                    camera.viewport[3]
                ),
            );
            inc(
                counters,
                &format!("camera.lod_adjust.{:.3}", camera.lod_adjust),
            );
            inc(
                counters,
                &format!(
                    "camera.scene.{}",
                    if camera.scene >= 0 { "set" } else { "none" }
                ),
            );
            inc(
                counters,
                &format!("camera.screen_polygons.{}", camera.screen_polygons.len()),
            );
            inc(
                counters,
                &format!("camera.screen_textures.{}", camera.screen_textures.len()),
            );
        }
        Block::AmbientLight(_) => inc(counters, "light.ambient"),
        Block::DirectionalLight(_) => inc(counters, "light.directional"),
        Block::PointLight(_) => inc(counters, "light.point"),
        Block::SpotLight(_) => inc(counters, "light.spot"),
        Block::CollisionData(data) => {
            inc(counters, "collision.total");
            inc(
                counters,
                &format!("collision.mode.{}", data.collision_mode.as_u32()),
            );
            inc(
                counters,
                &format!("collision.propagation.{}", data.propagation.as_u32()),
            );
            if data.bounding_volume.is_some() {
                inc(counters, "collision.with_volume");
                inc(
                    counters,
                    &format!(
                        "collision.with_volume.mode.{}.propagation.{}",
                        data.collision_mode.as_u32(),
                        data.propagation.as_u32()
                    ),
                );
            }
        }
        Block::StringExtra(extra) => {
            inc(counters, "string_extra.total");
            if extra.value.to_ascii_lowercase().contains("billboardup") {
                inc(counters, "string_extra.billboard_up");
            }
            if extra.value.to_ascii_lowercase().contains("zmode") {
                inc(counters, "string_extra.zmode");
            }
        }
        Block::TextKeyExtra(extra) => {
            inc(counters, "text_key_extra.total");
            add(counters, "text_key_extra.keys", extra.keys.len() as u64);
        }
        Block::Portal(_) => inc(counters, "portal.total"),
        Block::Room(_) => inc(counters, "room.total"),
        Block::RoomGroup(_) => inc(counters, "room_group.total"),
        _ => {}
    }
}

fn write_markdown(
    path: &Path,
    results: &[CorpusResult],
    manifest_errors: &[String],
) -> std::io::Result<()> {
    let mut out = String::new();
    out.push_str("# NIF translation audit\n\n");
    out.push_str("Generated by `tools/nifaudit`. This is parser + runtime coverage, not a promise of client fidelity.\n\n");
    out.push_str("Stage meanings:\n\n");
    out.push_str("- `Decode`: `typed` (explicit fields) or `opaque` (raw bytes).\n");
    out.push_str("- `Eval`: `none`, `input` (consumed by another system), `partial`, `full`.\n");
    out.push_str("- `Apply`: same stages, but only for an observable mesh/material/entity/simulation effect.\n");
    out.push_str("- `Verify`: `none`, `unit`, `visual`, `client`.\n\n");

    out.push_str("## Corpus totals\n\n");
    out.push_str(
        "| Corpus | Root | Files | Header OK | Body OK | Blocks | Opaque blocks | Failures |\n",
    );
    out.push_str("|---|---|---:|---:|---:|---:|---:|---:|\n");
    for result in results {
        let _ = writeln!(
            out,
            "| {} | `{}` | {} | {} | {} | {} | {} | {} |",
            result.label,
            result.root.display(),
            result.files,
            result.header_ok,
            result.body_ok,
            result.blocks,
            result.opaque_blocks,
            result.failures.len()
        );
    }
    out.push('\n');

    out.push_str("## Block reachability\n\n");
    out.push_str(
        "Reachable blocks are referenced from at least one trailer root. Orphans parse but never join the authored graph. A rootless file has no valid trailer root at all.\n\n",
    );
    out.push_str("| Corpus | Blocks | Reachable | Orphans | Rootless files |\n");
    out.push_str("|---|---:|---:|---:|---:|\n");
    for result in results {
        let _ = writeln!(
            out,
            "| {} | {} | {} | {} | {} |",
            result.label,
            result.blocks,
            result.reachable_blocks,
            result.orphan_blocks,
            result.rootless_files
        );
    }
    out.push('\n');
    if results.iter().any(|result| result.orphan_blocks != 0) {
        out.push_str("| Corpus | Orphan type | Blocks |\n|---|---|---:|\n");
        for result in results {
            for (name, count) in &result.orphan_types {
                let _ = writeln!(out, "| {} | `{name}` | {count} |", result.label);
            }
        }
        out.push('\n');
    }

    out.push_str("## Documented field losses\n\n");
    out.push_str("| Corpus | Documented fields |\n|---|---:|\n");
    for result in results {
        let _ = writeln!(
            out,
            "| {} | {} |",
            result.label, result.documented_field_total
        );
    }
    out.push('\n');
    out.push_str("| Corpus | Field | Count |\n|---|---|---:|\n");
    for result in results {
        for (field, count) in &result.documented_fields {
            let _ = writeln!(out, "| {} | `{field}` | {count} |", result.label);
        }
    }
    out.push('\n');

    out.push_str("## Coverage summary\n\n");
    out.push_str("| Corpus | Typed | Opaque | Eval full | Eval partial | Apply full | Apply partial | Verify unit | Verify visual | Verify client |\n");
    out.push_str("|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|\n");
    for result in results {
        let mut typed = 0u64;
        let mut opaque = 0u64;
        let mut eval_full = 0u64;
        let mut eval_partial = 0u64;
        let mut apply_full = 0u64;
        let mut apply_partial = 0u64;
        let mut verify_unit = 0u64;
        let mut verify_visual = 0u64;
        let mut verify_client = 0u64;
        for name in ALL_TYPES {
            let Some(spec) = specs::spec(name) else {
                continue;
            };
            match spec.decode {
                Decode::Typed => typed += 1,
                Decode::Opaque => opaque += 1,
            }
            match spec.eval {
                Stage::Full => eval_full += 1,
                Stage::Partial => eval_partial += 1,
                _ => {}
            }
            match spec.apply {
                Stage::Full => apply_full += 1,
                Stage::Partial => apply_partial += 1,
                _ => {}
            }
            match spec.verify {
                Verify::Unit => verify_unit += 1,
                Verify::Visual => verify_visual += 1,
                Verify::Client => verify_client += 1,
                Verify::None => {}
            }
        }
        let _ = writeln!(
            out,
            "| {} | {typed} | {opaque} | {eval_full} | {eval_partial} | {apply_full} | {apply_partial} | {verify_unit} | {verify_visual} | {verify_client} |",
            result.label
        );
    }
    out.push('\n');

    out.push_str("Counts in this summary are distinct types, not instances. A type with one authored block and one with a million weigh the same; the per-type table and relationship counters show corpus impact.\n\n");

    out.push_str("## Type coverage\n\n");
    out.push_str("Counts are header instances/files. A type with `input`/`partial` is not fully ported. `-` means the corpus has no instance; `corpus-absent` is not proof the type is irrelevant.\n\n");
    out.push_str("| Type | Instances (per corpus) | Files (per corpus) | Decode | Eval | Apply | Verify | Evidence / gap |\n");
    out.push_str("|---|---:|---:|---|---|---|---|---|\n");
    for name in ALL_TYPES {
        let Some(spec) = specs::spec(name) else {
            let _ = writeln!(
                out,
                "| `{name}` | {} | {} | missing | missing | missing | missing | manifest missing |",
                counts_text(results, name),
                files_text(results, name)
            );
            continue;
        };
        let _ = writeln!(
            out,
            "| `{name}` | {} | {} | {} | {} | {} | {} | {} |",
            counts_text(results, name),
            files_text(results, name),
            decode_text(spec.decode),
            stage_text(spec.eval),
            stage_text(spec.apply),
            verify_text(spec.verify),
            markdown_escape(spec.note)
        );
    }
    out.push('\n');

    out.push_str("## Relationship evidence\n\n");
    out.push_str("These counters are the evidence that drives the backlog. They count authored values that the current runtime does or does not consume.\n\n");
    let mut keys: BTreeSet<String> = BTreeSet::new();
    for result in results {
        keys.extend(result.counters.keys().cloned());
    }
    let mut key_list: Vec<_> = keys.into_iter().collect();
    key_list.sort();
    out.push_str("| Counter | ");
    for result in results {
        let _ = write!(out, "{} | ", result.label);
    }
    out.push('\n');
    out.push_str("|---|");
    for _ in results {
        out.push_str("---:|");
    }
    out.push('\n');
    for key in key_list {
        for result in results {
            if result.counter(&key) > 0 {
                break;
            }
        }
        let _ = write!(out, "| `{key}` | ");
        for result in results {
            let _ = write!(out, "{} | ", result.counter(&key));
        }
        out.push('\n');
    }
    out.push('\n');

    if !manifest_errors.is_empty() {
        out.push_str("## Manifest errors\n\n");
        for error in manifest_errors {
            let _ = writeln!(out, "- {error}");
        }
        out.push('\n');
    }

    out.push_str("## Audit corrections found before implementation\n\n");
    out.push_str("- `scene_light::audit_scene` was removed in RUNTIME-001. The manifest in `tools/nifaudit/src/specs.rs` is the only coverage source; the runtime no longer assigns block dispositions.\n");
    out.push_str("- Per-file dispositions mark only opaque blocks `Documented`. Typed blocks, including `NiCamera` and blocks with a CP949 string, are `Evaluated`; a lossy string is recorded in `documented_fields`, not as a block-level gap.\n");
    out.push_str("- A successful `nifdump --sweep-blocks` proves the parser consumed the file, not that the runtime used the fields.\n");
    out.push_str("- `NiStringExtraData` UserPropBuffer lines are typed by `nif_extras`; `billboard`/`billboardUp` and `zMode10/11` on emitter nodes drive billboard modes, while `Disable_Collisions` filters collision collection. Mass, friction, elasticity, unyielding and phantom stay authored `PhysicsProps` data: no measured movement consumer exists, so `CollisionBody` does not carry them. Every other key is classified in `NIF_EXTRAS.md`.\n");
    out.push_str("- `NiTextureTransformController` now honors slot 0 (base) and slot 2 (detail); slots 1/3/4/5/6 and shader-map targets are still ignored.\n");
    out.push_str("- `NiPSysEmitterCtlr` samples its full birth-rate curve and applies the EmitterActive visibility track; emitter parameter controllers are matched by modifier name. Mesh emitters, modifier/collider behavior and mesh particle rendering are closed (`P3.2`, `P3.3`, `P8.10`).\n");
    out.push_str("- `NiMaterialProperty` ambient/diffuse/specular/emissive/gloss/alpha now map through `material::AuthoredMaterial`; the legacy shader path uses authored ambient, texture-modulated emissive and coloured Blinn-Phong specular. Hair dye and non-NIF materials keep Bevy PBR.\n");
    out.push_str("- `NiColorData` is linear (mode 1) in both corpora and is consumed only through `NiPSysColorModifier`; the particle path samples it with `map_animation::ColorTrack` by particle age.\n");
    out.push_str("- The old 113-type registry is incomplete for the serialized set: `NPTR_ISShader_v2` and `NsPgToonExtraData` were opaque types in 3 files each (19 blocks each) and are now decoded as typed; `NiBSplineCompFloatInterpolator` and `NiBSplineCompPoint3Interpolator` are registered but absent from both corpora.\n");
    out.push_str("- Stage assignments in `tools/nifaudit/src/specs.rs` are reviewed code judgments with evidence references. The gate validates manifest completeness and consistency, not semantic correctness; visual/client verification is a separate column.\n");

    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, out)
}

fn write_json(
    path: &Path,
    results: &[CorpusResult],
    manifest_errors: &[String],
) -> std::io::Result<()> {
    let corpora: Vec<_> = results
        .iter()
        .map(|result| {
            let types: serde_json::Map<String, serde_json::Value> = result
                .types
                .iter()
                .map(|(name, count)| {
                    (
                        name.clone(),
                        json!({
                            "instances": count.instances,
                            "files": count.files,
                            "opaque": count.opaque,
                        }),
                    )
                })
                .collect();
            let counters: serde_json::Map<String, serde_json::Value> = result
                .counters
                .iter()
                .map(|(key, value)| (key.clone(), json!(value)))
                .collect();
            json!({
                "label": result.label,
                "root": result.root.display().to_string(),
                "files": result.files,
                "header_ok": result.header_ok,
                "body_ok": result.body_ok,
                "blocks": result.blocks,
                "opaque_blocks": result.opaque_blocks,
                "reachability": {
                    "reachable": result.reachable_blocks,
                    "orphans": result.orphan_blocks,
                    "rootless_files": result.rootless_files,
                    "orphan_types": result.orphan_types,
                },
                "types": types,
                "counters": counters,
                "failures": result.failures,
                "aliases": result.aliases,
                "material_color": {
                    "diffuse": result.color_diffuse,
                    "emissive": result.color_emissive,
                    "ambient": result.color_ambient,
                    "specular": result.color_specular,
                    "other": result.color_other,
                    "sources": result.color_sources,
                },
                "color_data": {
                    "total": result.color_data_total,
                    "modes": result.color_data_modes,
                    "refs": result.color_data_refs,
                },
            })
        })
        .collect();

    let specs: serde_json::Map<String, serde_json::Value> = ALL_TYPES
        .iter()
        .filter_map(|name| {
            specs::spec(name).map(|spec| {
                (
                    name.to_string(),
                    json!({
                        "decode": decode_text(spec.decode),
                        "eval": stage_text(spec.eval),
                        "apply": stage_text(spec.apply),
                        "verify": verify_text(spec.verify),
                        "evidence": spec.evidence,
                        "note": spec.note,
                    }),
                )
            })
        })
        .collect();

    let document = json!({
        "tool": "nifaudit",
        "stage_legend": {
            "decode": ["typed", "opaque"],
            "eval": ["none", "input", "partial", "full"],
            "apply": ["none", "input", "partial", "full"],
            "verify": ["none", "unit", "visual", "client"],
        },
        "corpora": corpora,
        "specs": specs,
        "manifest_errors": manifest_errors,
    });

    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, serde_json::to_string_pretty(&document).unwrap())
}

fn counts_text(results: &[CorpusResult], name: &str) -> String {
    results
        .iter()
        .map(|result| {
            let count = result.count(name);
            if count == 0 {
                "-".to_string()
            } else {
                count.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join(" / ")
}

fn files_text(results: &[CorpusResult], name: &str) -> String {
    results
        .iter()
        .map(|result| result.files_for(name).to_string())
        .collect::<Vec<_>>()
        .join(" / ")
}

fn decode_text(decode: Decode) -> &'static str {
    match decode {
        Decode::Typed => "typed",
        Decode::Opaque => "opaque",
    }
}

fn stage_text(stage: Stage) -> &'static str {
    match stage {
        Stage::None => "none",
        Stage::Input => "input",
        Stage::Partial => "partial",
        Stage::Full => "full",
    }
}

fn verify_text(verify: Verify) -> &'static str {
    match verify {
        Verify::None => "none",
        Verify::Unit => "unit",
        Verify::Visual => "visual",
        Verify::Client => "client",
    }
}

fn markdown_escape(value: &str) -> String {
    value.replace('|', "\\|")
}
