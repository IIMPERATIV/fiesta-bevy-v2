//! Task board validator and roadmap generator.
//!
//! Reads the frontmatter of every task under `docs/tasks/<category>/{ToDo,Done}`
//! and checks ids, status, placement, evidence paths and dependencies. With
//! `--write` it regenerates `docs/tasks/ROADMAP.md`; without it, the tool fails
//! when the roadmap is stale.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, ExitCode};

use serde_json::json;

const STATUSES: [&str; 4] = ["todo", "done", "blocked", "reference"];

#[derive(Clone, Debug)]
struct Task {
    path: PathBuf,
    rel: String,
    id: String,
    title: String,
    category: String,
    status: String,
    priority: Option<String>,
    depends_on: Vec<String>,
    evidence: Vec<String>,
}

/// Every path in the git index, normalized to forward slashes.
///
/// Evidence has to exist in the checkout that CI sees, not only on the local
/// disk. A local-only file such as `AGENTS.md` can otherwise make the local
/// taskboard green while GitHub Actions fails.
#[derive(Clone, Debug, Default)]
struct TrackedFiles {
    files: BTreeSet<String>,
}

impl TrackedFiles {
    fn from_repo(root: &Path) -> Result<Self, String> {
        let output = Command::new("git")
            .arg("-C")
            .arg(root)
            .args(["ls-files", "-z"])
            .output()
            .map_err(|error| format!("git ls-files: {error}"))?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(format!("git ls-files failed: {}", stderr.trim()));
        }
        let files = output
            .stdout
            .split(|byte| *byte == 0)
            .filter(|entry| !entry.is_empty())
            .filter_map(|entry| normalize_evidence(&String::from_utf8_lossy(entry)))
            .collect();
        Ok(Self { files })
    }

    fn contains_evidence(&self, evidence: &str) -> bool {
        let Some(normalized) = normalize_evidence(evidence) else {
            return false;
        };
        if self.files.contains(&normalized) {
            return true;
        }
        let prefix = format!("{normalized}/");
        self.files.iter().any(|file| file.starts_with(&prefix))
    }
}

fn normalize_evidence(value: &str) -> Option<String> {
    let mut normalized = value.replace('\\', "/");
    while normalized.starts_with("./") {
        normalized.drain(..2);
    }
    while normalized.ends_with('/') {
        normalized.pop();
    }
    if normalized.is_empty() || normalized.contains(':') {
        return None;
    }
    if normalized
        .split('/')
        .any(|part| part.is_empty() || part == "." || part == "..")
    {
        return None;
    }
    let path = Path::new(&normalized);
    if path.is_absolute() || path.has_root() {
        return None;
    }
    if path
        .components()
        .any(|component| matches!(component, Component::RootDir | Component::ParentDir))
    {
        return None;
    }
    Some(normalized)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "-h" || a == "--help") {
        usage();
        return ExitCode::SUCCESS;
    }
    let write = args.iter().any(|a| a == "--write");
    let badges_dir = if let Some(index) = args.iter().position(|a| a == "--badges") {
        match args.get(index + 1) {
            Some(dir) => Some(PathBuf::from(dir)),
            None => {
                eprintln!("--badges needs a directory");
                return ExitCode::from(2);
            }
        }
    } else {
        None
    };
    let root = repo_root();
    let tasks_dir = root.join("docs/tasks");
    let roadmap_path = tasks_dir.join("ROADMAP.md");
    let tracked = match TrackedFiles::from_repo(&root) {
        Ok(tracked) => tracked,
        Err(error) => {
            eprintln!("taskboard: {error}");
            return ExitCode::FAILURE;
        }
    };

    let mut tasks = Vec::new();
    let mut errors = Vec::new();
    collect(&tasks_dir, &root, &mut tasks, &mut errors);

    let mut by_id: BTreeMap<String, &Task> = BTreeMap::new();
    for task in &tasks {
        if let Some(previous) = by_id.insert(task.id.clone(), task) {
            errors.push(format!(
                "duplicate id {} in {} and {}",
                task.id, task.rel, previous.rel
            ));
        }
    }

    for task in &tasks {
        if task.status == "reference" {
            continue;
        }
        if !STATUSES.contains(&task.status.as_str()) {
            errors.push(format!("{}: invalid status '{}'", task.rel, task.status));
        }
        let expected_category = task
            .path
            .strip_prefix(&tasks_dir)
            .ok()
            .and_then(|path| path.components().next())
            .and_then(|component| component.as_os_str().to_str())
            .unwrap_or("");
        if expected_category != task.category {
            errors.push(format!(
                "{}: category '{}' does not match folder '{}'",
                task.rel, task.category, expected_category
            ));
        }
        let parent = task
            .path
            .parent()
            .and_then(|p| p.file_name())
            .and_then(|s| s.to_str())
            .unwrap_or("");
        match task.status.as_str() {
            "todo" | "blocked" if parent != "ToDo" => {
                errors.push(format!(
                    "{}: status {} outside ToDo/",
                    task.rel, task.status
                ));
            }
            "done" if parent != "Done" => {
                errors.push(format!("{}: status done outside Done/", task.rel));
            }
            _ => {}
        }
        if let Some(priority) = &task.priority {
            let valid = matches!(
                priority.as_str(),
                "p0" | "p1" | "p2" | "p3" | "p4" | "p5" | "p6"
            );
            if !valid {
                errors.push(format!("{}: invalid priority '{}'", task.rel, priority));
            }
        }
        for evidence in &task.evidence {
            if !tracked.contains_evidence(evidence) {
                let state = if root.join(evidence).exists() {
                    "exists locally but is not tracked by git"
                } else {
                    "is not tracked by git"
                };
                errors.push(format!(
                    "{}: evidence '{}' {}",
                    task.rel, evidence, state
                ));
            }
        }
        for dependency in &task.depends_on {
            if !by_id.contains_key(dependency) {
                errors.push(format!("{}: unknown dependency '{}'", task.rel, dependency));
            }
        }
    }

    if let Some(dir) = &badges_dir {
        if errors.is_empty() {
            if let Err(error) = write_badges(&root, &tasks, dir) {
                eprintln!("badges: {error}");
                return ExitCode::FAILURE;
            }
            println!(
                "taskboard: {} tasks, {} open, {} done",
                tasks.len(),
                open_count(&tasks),
                tasks.iter().filter(|t| t.status == "done").count()
            );
            return ExitCode::SUCCESS;
        }
    } else {
        let generated = roadmap(&tasks);
        if write {
            if errors.is_empty() {
                if let Err(error) = fs::write(&roadmap_path, &generated) {
                    eprintln!("write {}: {error}", roadmap_path.display());
                    return ExitCode::FAILURE;
                }
                println!(
                    "taskboard: {} tasks, {} open, {} done",
                    tasks.len(),
                    open_count(&tasks),
                    tasks.iter().filter(|t| t.status == "done").count()
                );
                return ExitCode::SUCCESS;
            }
        } else {
            match fs::read_to_string(&roadmap_path) {
                Ok(existing) if existing.replace("\r\n", "\n").replace('\r', "\n") == generated => {}
                Ok(_) => errors.push(
                    "docs/tasks/ROADMAP.md is stale; run cargo run -p taskboard -- --write".to_string(),
                ),
                Err(_) => errors.push(
                    "docs/tasks/ROADMAP.md is missing; run cargo run -p taskboard -- --write"
                        .to_string(),
                ),
            }
        }
    }

    if !errors.is_empty() {
        eprintln!("taskboard errors:");
        for error in &errors {
            eprintln!("  {error}");
        }
        return ExitCode::FAILURE;
    }

    println!(
        "taskboard: {} tasks, {} open, {} done",
        tasks.len(),
        open_count(&tasks),
        tasks.iter().filter(|t| t.status == "done").count()
    );
    ExitCode::SUCCESS
}

fn usage() {
    eprintln!("taskboard [--check|--write|--badges DIR]");
    eprintln!("  --check  validate the board and fail when ROADMAP.md is stale (default)");
    eprintln!("  --write  validate the board and regenerate docs/tasks/ROADMAP.md");
    eprintln!("  --badges DIR  write shields.io endpoint JSON files (roadmap, corpus, nif)");
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap_or_else(|_| PathBuf::from("."))
}

fn collect(dir: &Path, root: &Path, tasks: &mut Vec<Task>, errors: &mut Vec<String>) {
    let Ok(entries) = fs::read_dir(dir) else {
        errors.push(format!("cannot read {}", dir.display()));
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect(&path, root, tasks, errors);
        } else if path.is_file() {
            let parent = path
                .parent()
                .and_then(|p| p.file_name())
                .and_then(|s| s.to_str())
                .unwrap_or("");
            if parent != "Done" && parent != "ToDo" {
                continue;
            }
            if path.extension().and_then(|e| e.to_str()) != Some("md") {
                continue;
            }
            match parse_task(&path, root) {
                Ok(task) => tasks.push(task),
                Err(error) => errors.push(error),
            }
        }
    }
}

fn parse_task(path: &Path, root: &Path) -> Result<Task, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut lines = text.lines();
    let first = lines
        .next()
        .map(|line| line.trim_start_matches('\u{feff}').trim_end());
    if first != Some("---") {
        return Err(format!("{}: missing frontmatter", path.display()));
    }
    let mut fields: BTreeMap<String, String> = BTreeMap::new();
    let mut lists: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut current: Option<String> = None;
    let mut closed = false;
    for line in lines {
        if line.trim_end() == "---" {
            closed = true;
            break;
        }
        if let Some(rest) = line.strip_prefix("  - ") {
            if let Some(key) = &current {
                lists
                    .entry(key.clone())
                    .or_default()
                    .push(rest.trim().to_string());
            }
            continue;
        }
        if line.starts_with(' ') {
            continue;
        }
        if let Some((key, value)) = line.split_once(':') {
            let key = key.trim().to_string();
            let value = value.trim().to_string();
            if value.is_empty() {
                current = Some(key.clone());
                lists.entry(key).or_default();
            } else {
                current = None;
                fields.insert(key, value);
            }
        }
    }
    if !closed {
        return Err(format!("{}: unclosed frontmatter", path.display()));
    }

    let id = required(&fields, "id", path)?;
    let title = required(&fields, "title", path)?;
    let category = required(&fields, "category", path)?;
    let status = required(&fields, "status", path)?;
    let priority = fields.get("priority").cloned();
    let depends_on = inline_list(fields.get("depends_on").map(String::as_str).unwrap_or(""))
        .into_iter()
        .chain(lists.get("depends_on").cloned().unwrap_or_default())
        .collect();
    let evidence = lists.get("evidence").cloned().unwrap_or_default();

    let rel = path
        .strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/");

    Ok(Task {
        path: path.to_path_buf(),
        rel,
        id,
        title,
        category,
        status,
        priority,
        depends_on,
        evidence,
    })
}

fn required(fields: &BTreeMap<String, String>, key: &str, path: &Path) -> Result<String, String> {
    fields
        .get(key)
        .filter(|value| !value.is_empty())
        .cloned()
        .ok_or_else(|| format!("{}: missing {key}", path.display()))
}

fn inline_list(value: &str) -> Vec<String> {
    let value = value.trim();
    let value = value.trim_start_matches('[').trim_end_matches(']');
    if value.trim().is_empty() {
        return Vec::new();
    }
    value
        .split(',')
        .map(|item| item.trim().trim_matches('"').trim_matches('\'').to_string())
        .filter(|item| !item.is_empty())
        .collect()
}

fn open_count(tasks: &[Task]) -> usize {
    tasks
        .iter()
        .filter(|task| task.status == "todo" || task.status == "blocked")
        .count()
}

fn priority_rank(priority: &Option<String>) -> u8 {
    match priority.as_deref() {
        Some("p0") => 0,
        Some("p1") => 1,
        Some("p2") => 2,
        Some("p3") => 3,
        Some("p4") => 4,
        Some("p5") => 5,
        Some("p6") => 6,
        _ => 99,
    }
}

fn roadmap(tasks: &[Task]) -> String {
    let mut open: Vec<&Task> = tasks
        .iter()
        .filter(|task| task.status == "todo" || task.status == "blocked")
        .collect();
    open.sort_by(|a, b| {
        priority_rank(&a.priority)
            .cmp(&priority_rank(&b.priority))
            .then_with(|| a.category.cmp(&b.category))
            .then_with(|| a.id.cmp(&b.id))
    });

    let mut out = String::new();
    out.push_str("# Roadmap\n\n");
    out.push_str("Generated by `cargo run -p taskboard -- --write`. Do not edit by hand.\n\n");
    out.push_str(&format!(
        "Open: {}. Done: {}.\n\n",
        open_count(tasks),
        tasks.iter().filter(|task| task.status == "done").count()
    ));
    if open.is_empty() {
        out.push_str("No open tasks.\n");
        return out;
    }
    out.push_str("| Priority | ID | Category | Task | Status | Depends on |\n");
    out.push_str("|---|---|---|---|---|---|\n");
    for task in open {
        let link = task.rel.strip_prefix("docs/tasks/").unwrap_or(&task.rel);
        let depends = if task.depends_on.is_empty() {
            "-".to_string()
        } else {
            task.depends_on.join(", ")
        };
        out.push_str(&format!(
            "| {} | [{}]({}) | {} | {} | {} | {} |\n",
            task.priority.as_deref().unwrap_or("-"),
            task.id,
            link,
            task.category,
            task.title.replace('|', "\\|"),
            task.status,
            depends.replace('|', "\\|")
        ));
    }
    out
}

fn write_badges(root: &Path, tasks: &[Task], dir: &Path) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|error| format!("create {}: {error}", dir.display()))?;

    let done = tasks.iter().filter(|task| task.status == "done").count();
    let total = tasks.len();
    let roadmap_percent = percent(done, total);
    write_badge(
        dir,
        "roadmap.json",
        &json!({
            "schemaVersion": 1,
            "label": "roadmap",
            "message": format!("{done}/{total} done"),
            "color": color_for(roadmap_percent),
        }),
    )?;

    let coverage_path = root.join("docs/generated/coverage.json");
    let coverage_text = fs::read_to_string(&coverage_path)
        .map_err(|error| format!("read {}: {error}", coverage_path.display()))?;
    let coverage: serde_json::Value =
        serde_json::from_str(&coverage_text).map_err(|error| format!("parse coverage.json: {error}"))?;
    let files = coverage["files"]
        .as_array()
        .ok_or_else(|| "coverage.json: files is not an array".to_string())?;
    let parsed = files
        .iter()
        .filter(|file| file["disposition"] == "Parsed")
        .count();
    write_badge(
        dir,
        "corpus.json",
        &json!({
            "schemaVersion": 1,
            "label": "corpus",
            "message": format!("{}/{} parsed", thousands(parsed), thousands(files.len())),
            "color": "brightgreen",
        }),
    )?;

    let nif_path = root.join("docs/generated/NIF_TRANSLATION_AUDIT.json");
    let nif_text = fs::read_to_string(&nif_path)
        .map_err(|error| format!("read {}: {error}", nif_path.display()))?;
    let nif: serde_json::Value =
        serde_json::from_str(&nif_text).map_err(|error| format!("parse NIF audit: {error}"))?;
    let types = nif["corpora"][0]["types"]
        .as_object()
        .ok_or_else(|| "NIF audit: corpora[0].types is not an object".to_string())?;
    let specs = nif["specs"]
        .as_object()
        .ok_or_else(|| "NIF audit: specs is not an object".to_string())?;
    let mut total_types = 0usize;
    let mut applied_types = 0usize;
    for (name, count) in types {
        if count["instances"].as_u64().unwrap_or(0) == 0 {
            continue;
        }
        total_types += 1;
        let apply = specs
            .get(name)
            .and_then(|spec| spec["apply"].as_str())
            .unwrap_or("none");
        if apply == "full" || apply == "partial" {
            applied_types += 1;
        }
    }
    let nif_percent = percent(applied_types, total_types);
    write_badge(
        dir,
        "nif.json",
        &json!({
            "schemaVersion": 1,
            "label": "NIF runtime",
            "message": format!("{applied_types}/{total_types} types"),
            "color": color_for(nif_percent),
        }),
    )?;

    Ok(())
}

fn write_badge(dir: &Path, name: &str, value: &serde_json::Value) -> Result<(), String> {
    let path = dir.join(name);
    let text = serde_json::to_string_pretty(value).map_err(|error| error.to_string())?;
    fs::write(&path, text).map_err(|error| format!("write {}: {error}", path.display()))
}

fn percent(part: usize, total: usize) -> usize {
    if total == 0 {
        0
    } else {
        part * 100 / total
    }
}

fn color_for(percent: usize) -> &'static str {
    if percent >= 75 {
        "green"
    } else if percent >= 50 {
        "yellow"
    } else if percent >= 25 {
        "orange"
    } else {
        "red"
    }
}

fn thousands(value: usize) -> String {
    let digits = value.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, ch) in digits.chars().rev().enumerate() {
        if index > 0 && index % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out.chars().rev().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static NEXT: AtomicUsize = AtomicUsize::new(0);

    fn tracked(paths: &[&str]) -> TrackedFiles {
        TrackedFiles {
            files: paths.iter().map(|path| (*path).to_string()).collect(),
        }
    }

    fn temp_dir() -> PathBuf {
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "fiesta_taskboard_{}_{id}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("create temp dir");
        path
    }

    fn git(dir: &Path, args: &[&str]) {
        let status = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(args)
            .status()
            .expect("run git");
        assert!(status.success(), "git {:?} failed", args);
    }

    #[test]
    fn tracked_file_passes() {
        let files = tracked(&["README.md"]);
        assert!(files.contains_evidence("README.md"));
        assert!(files.contains_evidence("./README.md"));
    }

    #[test]
    fn tracked_directory_passes() {
        let files = tracked(&["crates/fiesta-audio/src/lib.rs"]);
        assert!(files.contains_evidence("crates/fiesta-audio"));
        assert!(files.contains_evidence("crates/fiesta-audio/"));
        assert!(files.contains_evidence("crates/fiesta-audio/src"));
    }

    #[test]
    fn untracked_local_file_fails() {
        let files = tracked(&["README.md"]);
        assert!(!files.contains_evidence("local-only.txt"));
    }

    #[test]
    fn ignored_local_file_is_not_collected() {
        let dir = temp_dir();
        fs::write(dir.join(".gitignore"), "local-only.txt\n").expect("write gitignore");
        fs::write(dir.join("tracked.txt"), "tracked").expect("write tracked");
        fs::write(dir.join("local-only.txt"), "local").expect("write ignored");
        git(&dir, &["init", "-q"]);
        git(&dir, &["add", ".gitignore", "tracked.txt"]);

        let files = TrackedFiles::from_repo(&dir).expect("read tracked files");
        assert!(files.contains_evidence("tracked.txt"));
        assert!(!files.contains_evidence("local-only.txt"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn absolute_and_parent_paths_are_rejected() {
        let files = tracked(&["README.md"]);
        assert!(!files.contains_evidence("../README.md"));
        assert!(!files.contains_evidence("docs/../README.md"));
        assert!(!files.contains_evidence("/README.md"));
        assert!(!files.contains_evidence("C:/README.md"));
        assert!(!files.contains_evidence(""));
    }

    #[test]
    fn windows_separators_are_normalized() {
        let files = tracked(&["game/src/main.rs"]);
        assert!(files.contains_evidence("game\\src\\main.rs"));
        assert!(files.contains_evidence("game\\src"));
    }

    #[test]
    fn non_repo_is_an_error() {
        let dir = temp_dir();
        assert!(TrackedFiles::from_repo(&dir).is_err());
        let _ = fs::remove_dir_all(&dir);
    }
}
