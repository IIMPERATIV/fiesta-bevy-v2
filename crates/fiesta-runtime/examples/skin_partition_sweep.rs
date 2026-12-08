//! Proof sweep for `NiSkinPartition` (NIF-P9.6).
//!
//! `partition_coverage` proves the runtime partition path: every partition
//! vertex maps onto the `SkinPart` influences and no vertex is uncovered.
//! `compare_skin_partition` records how many vertices the old global
//! `NiSkinData` path would have weighed differently, which is the evidence
//! for choosing the partition path.

use std::fs;
use std::path::{Path, PathBuf};

use fiesta_nif::Block;
use fiesta_runtime::skin::{compare_skin_partition, partition_coverage};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() < 2 || args.len() % 2 != 0 {
        eprintln!("usage: skin_partition_sweep <label> <client-root> [<label> <root> ...]");
        std::process::exit(2);
    }
    let mut failed = false;
    for pair in args.chunks(2) {
        let label = &pair[0];
        let root = PathBuf::from(&pair[1]);
        let totals = sweep_root(&root);
        println!(
            "{label}: files={} shapes={} partitions={} partition_vertices={} uncovered={} runtime_mismatches={} global_weight_differences={}",
            totals.files,
            totals.shapes,
            totals.coverage.partitions,
            totals.coverage.partition_vertices,
            totals.coverage.uncovered_vertices,
            totals.coverage.runtime_mismatches,
            totals.global_weight_mismatches
        );
        if totals.coverage.runtime_mismatches != 0 || totals.coverage.uncovered_vertices != 0 {
            failed = true;
        }
    }
    if failed {
        std::process::exit(1);
    }
}

#[derive(Default)]
struct Totals {
    files: usize,
    shapes: usize,
    coverage: fiesta_runtime::skin::PartitionCoverage,
    global_weight_mismatches: usize,
}

fn sweep_root(root: &Path) -> Totals {
    let mut totals = Totals::default();
    for dir in ["reschar", "reseffect", "resmenu"] {
        let path = root.join(dir);
        if path.is_dir() {
            walk(&path, &mut totals);
        }
    }
    totals
}

fn walk(dir: &Path, totals: &mut Totals) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            walk(&path, totals);
            continue;
        }
        if !path
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("nif"))
        {
            continue;
        }
        let Ok(data) = fs::read(&path) else {
            continue;
        };
        let Ok(nif) = fiesta_nif::parse(&data) else {
            continue;
        };
        totals.files += 1;
        for block in &nif.blocks {
            let (Block::TriStrips(geom) | Block::TriShape(geom)) = block else {
                continue;
            };
            let Some(coverage) = partition_coverage(&nif, geom) else {
                continue;
            };
            totals.shapes += 1;
            totals.coverage.partitions += coverage.partitions;
            totals.coverage.partition_vertices += coverage.partition_vertices;
            totals.coverage.uncovered_vertices += coverage.uncovered_vertices;
            totals.coverage.runtime_mismatches += coverage.runtime_mismatches;
            if let Some(comparison) = compare_skin_partition(&nif, geom) {
                totals.global_weight_mismatches += comparison.weight_mismatches;
            }
        }
    }
}
