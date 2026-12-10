//! Corpus report for typed NIF extra-data keys.
//!
//! Usage: cargo run -q -p fiesta-runtime --example extras_report -- <client-root>

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use fiesta_runtime::nif_extras::{extra_keys, ExtraClass, ExtraSource};

fn main() {
    let roots: Vec<String> = std::env::args().skip(1).collect();
    if roots.is_empty() {
        eprintln!("usage: extras_report <client-root> [legacy-root]");
        std::process::exit(2);
    }
    let mut counts: BTreeMap<(String, u8, u8), usize> = BTreeMap::new();
    let mut files = 0usize;
    let mut failures = 0usize;
    for root in &roots {
        let mut stack = vec![PathBuf::from(root.clone())];
        while let Some(path) = stack.pop() {
            if path.is_dir() {
                if let Ok(entries) = std::fs::read_dir(&path) {
                    for entry in entries.flatten() {
                        stack.push(entry.path());
                    }
                }
                continue;
            }
            if !path
                .extension()
                .and_then(|extension| extension.to_str())
                .is_some_and(|extension| extension.eq_ignore_ascii_case("nif"))
            {
                continue;
            }
            let Ok(data) = std::fs::read(&path) else {
                continue;
            };
            let Ok(nif) = fiesta_nif::parse(&data) else {
                failures += 1;
                continue;
            };
            files += 1;
            for key in extra_keys(&nif) {
                let class = match key.class {
                    ExtraClass::Metadata => 0,
                    ExtraClass::RenderState => 1,
                    ExtraClass::Animation => 2,
                    ExtraClass::Gameplay => 3,
                    ExtraClass::Unknown => 4,
                };
                let source = match key.source {
                    ExtraSource::String => 0,
                    ExtraSource::Integer => 1,
                    ExtraSource::Float => 2,
                    ExtraSource::Boolean => 3,
                    ExtraSource::Integers => 4,
                    ExtraSource::Color => 5,
                    ExtraSource::TextKey => 6,
                };
                *counts.entry((key.key, class, source)).or_default() += 1;
            }
        }
    }
    println!("# NIF extra-data keys\n");
    println!(
        "Generated from {} gate corpora: {} NIFs, {} parse failures. Classification is the runtime registry in `fiesta-runtime::nif_extras`; `unknown` keys are the census gate.\n",
        roots.len(),
        files,
        failures
    );
    println!("| Key | Class | Source | Blocks |");
    println!("|---|---|---|---:|");
    let class_names = ["metadata", "render", "animation", "gameplay", "unknown"];
    let source_names = [
        "string", "integer", "float", "boolean", "integers", "color", "textkey",
    ];
    for ((key, class, source), count) in counts {
        println!(
            "| `{}` | {} | {} | {} |",
            key.replace('|', "\\|"),
            class_names[class as usize],
            source_names[source as usize],
            count
        );
    }
    let _ = Path::new("");
}

