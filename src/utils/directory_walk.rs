//! Expand directory `-i` inputs into files (and `Zarr` store roots) before the pipeline.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use log::debug;

use crate::config::RuntimeConfig;
use crate::utils::path_string_helper::{sanitize_filename, should_ignore_path};
use crate::utils::zarr_paths::is_zarr_store_root_path;

/// One pipeline input after optional directory expansion.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpandedInput {
    /// Path passed to Phase 1.
    pub path: String,
    /// True when this path was discovered by walking a directory argument.
    pub from_walk: bool,
    /// Directory argument that produced this path, if walked.
    pub walk_root: Option<String>,
}

/// Expand directory inputs. Files and missing paths are kept as-is.
///
/// A `Zarr` store root is emitted as one path and is not descended. Other directories are
/// walked recursively for regular files; nested `.zarr` directories are emitted as store roots.
/// Existing `[filter]` ignore rules apply to children (including ignored directories such as
/// hidden names when `ignore_hidden_files` is set). Directory symlinks are not followed.
#[must_use]
pub fn expand_directory_inputs(paths: &[String], config: &RuntimeConfig) -> Vec<ExpandedInput> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for raw in paths {
        expand_one(raw, config, &mut out, &mut seen);
    }
    out
}

fn expand_one(
    raw: &str,
    config: &RuntimeConfig,
    out: &mut Vec<ExpandedInput>,
    seen: &mut HashSet<String>,
) {
    let path = Path::new(raw);
    if !path.exists() {
        push_unique(
            out,
            seen,
            ExpandedInput {
                path: raw.to_string(),
                from_walk: false,
                walk_root: None,
            },
        );
        return;
    }
    if path.is_file() || (path.is_dir() && is_zarr_store_root_path(raw)) {
        push_unique(
            out,
            seen,
            ExpandedInput {
                path: raw.to_string(),
                from_walk: false,
                walk_root: None,
            },
        );
        return;
    }
    if path.is_dir() {
        let mut walked = Vec::new();
        walk_dir(path, raw, config, &mut walked);
        walked.sort();
        for child in walked {
            push_unique(
                out,
                seen,
                ExpandedInput {
                    path: child,
                    from_walk: true,
                    walk_root: Some(raw.to_string()),
                },
            );
        }
        return;
    }
    push_unique(
        out,
        seen,
        ExpandedInput {
            path: raw.to_string(),
            from_walk: false,
            walk_root: None,
        },
    );
}

fn walk_dir(dir: &Path, walk_root: &str, config: &RuntimeConfig, out: &mut Vec<String>) {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) => {
            debug!("Skipping unreadable directory {}: {e}", dir.display());
            return;
        }
    };
    let mut children: Vec<PathBuf> = entries.filter_map(|e| e.ok().map(|e| e.path())).collect();
    children.sort();
    for child in children {
        let Some(child_str) = child.to_str().map(str::to_string) else {
            debug!("Skipping non-UTF-8 path under {walk_root}");
            continue;
        };
        if should_ignore_path(&child_str, config) {
            debug!("Skipping {child_str} (matches ignore filter)");
            continue;
        }
        let file_type = match fs::symlink_metadata(&child) {
            Ok(m) => m.file_type(),
            Err(e) => {
                debug!("Skipping {}: {e}", child.display());
                continue;
            }
        };
        if file_type.is_symlink() {
            handle_symlink(&child, &child_str, walk_root, out);
            continue;
        }
        if file_type.is_dir() {
            if is_zarr_store_root_path(&child_str) {
                out.push(child_str);
            } else {
                walk_dir(&child, walk_root, config, out);
            }
            continue;
        }
        if file_type.is_file() {
            out.push(child_str);
        }
    }
}

fn handle_symlink(child: &Path, child_str: &str, walk_root: &str, out: &mut Vec<String>) {
    match fs::metadata(child) {
        Ok(meta) if meta.is_file() => out.push(child_str.to_string()),
        Ok(meta) if meta.is_dir() => {
            debug!("Skipping directory symlink {child_str} under {walk_root}");
        }
        Ok(_) => {}
        Err(e) => debug!("Skipping symlink {child_str}: {e}"),
    }
}

fn push_unique(out: &mut Vec<ExpandedInput>, seen: &mut HashSet<String>, item: ExpandedInput) {
    if seen.insert(item.path.clone()) {
        out.push(item);
    }
}

/// Output filename stem (before `.zahirscan.out`) for each expanded path.
///
/// Explicit file inputs keep the basename. Walked files at the walk-root top level also keep
/// the basename. Nested walked files use a flattened relative path (`c1/same.txt` → `c1__same.txt`)
/// so two directories cannot overwrite each other. If a nested flattened name still collides,
/// the walk-root basename is prefixed.
#[must_use]
pub fn output_stems_for_expanded(expanded: &[ExpandedInput]) -> HashMap<String, String> {
    let mut assigned: Vec<(String, String, bool)> = expanded
        .iter()
        .map(|item| (item.path.clone(), preferred_stem(item), item.from_walk))
        .collect();

    uniquify_walked_stems(expanded, &mut assigned, false);
    uniquify_walked_stems(expanded, &mut assigned, true);

    assigned
        .into_iter()
        .map(|(path, stem, _)| (path, stem))
        .collect()
}

fn uniquify_walked_stems(
    expanded: &[ExpandedInput],
    assigned: &mut [(String, String, bool)],
    prefix_root: bool,
) {
    let mut counts: HashMap<String, usize> = HashMap::new();
    for (_, stem, _) in assigned.iter() {
        *counts.entry(stem.clone()).or_insert(0) += 1;
    }
    for (i, item) in expanded.iter().enumerate() {
        if !item.from_walk {
            continue;
        }
        let stem = assigned[i].1.clone();
        if counts.get(&stem).copied().unwrap_or(0) > 1 {
            assigned[i].1 = if prefix_root {
                collision_stem(item)
            } else {
                nested_or_prefixed_stem(item)
            };
        }
    }
}

fn preferred_stem(item: &ExpandedInput) -> String {
    let basename = basename_of(&item.path);
    if !item.from_walk {
        return sanitize_filename(&basename);
    }
    let rel = relative_to_root(&item.path, item.walk_root.as_deref());
    if rel.contains('/') {
        flatten_relative(&rel)
    } else {
        sanitize_filename(&basename)
    }
}

fn nested_or_prefixed_stem(item: &ExpandedInput) -> String {
    let rel = relative_to_root(&item.path, item.walk_root.as_deref());
    if rel.contains('/') {
        flatten_relative(&rel)
    } else {
        collision_stem(item)
    }
}

fn collision_stem(item: &ExpandedInput) -> String {
    let rel = relative_to_root(&item.path, item.walk_root.as_deref());
    let root_name = item
        .walk_root
        .as_deref()
        .map(basename_of)
        .filter(|s| !s.is_empty() && s != ".")
        .unwrap_or_else(|| "walk".to_string());
    if rel.is_empty() {
        sanitize_filename(&format!("{root_name}__{}", basename_of(&item.path)))
    } else {
        flatten_relative(&format!("{root_name}/{rel}"))
    }
}

fn relative_to_root(path: &str, walk_root: Option<&str>) -> String {
    let Some(root) = walk_root else {
        return basename_of(path);
    };
    let path_p = Path::new(path);
    let root_p = Path::new(root);
    if let Ok(rel) = path_p.strip_prefix(root_p)
        && let Some(s) = rel.to_str()
    {
        return s.replace('\\', "/");
    }
    let root_trim = root.trim_end_matches(['/', '\\']);
    Path::new(path)
        .strip_prefix(root_trim)
        .ok()
        .and_then(|rel| rel.to_str().map(|s| s.replace('\\', "/")))
        .unwrap_or_else(|| basename_of(path))
}

fn flatten_relative(rel: &str) -> String {
    let normalized = rel.replace('\\', "/");
    let joined = normalized
        .split('/')
        .filter(|p| !p.is_empty() && *p != ".")
        .collect::<Vec<_>>()
        .join("__");
    sanitize_filename(&joined)
}

fn basename_of(path: &str) -> String {
    Path::new(path.trim_end_matches(['/', '\\']))
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(crate::PKG_NAME)
        .to_string()
}
