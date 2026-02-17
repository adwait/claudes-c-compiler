//! #include resolution: GCC-compatible search order, caching, include guards.

use std::path::{Path, PathBuf};

use crate::common::fx_hash::FxHashMap;

const MAX_INCLUDE_DEPTH: usize = 200;

/// Cache key for include resolution: (path, is_system, current_dir).
pub type IncludeCacheKey = (String, bool, String);

/// Detect classic include guard: #ifndef GUARD\n#define GUARD\n...\n#endif at start.
/// Returns None if file has #else/#elif at outermost level, code before #ifndef, or content after #endif.
pub fn detect_include_guard(source: &str) -> Option<String> {
    let lines: Vec<&str> = source.lines().collect();
    if lines.len() < 3 {
        return None;
    }
    let mut i = 0;
    while i < lines.len() && lines[i].trim().is_empty() {
        i += 1;
    }
    if i >= lines.len() {
        return None;
    }
    let first = lines[i].trim();
    if !first.starts_with("#ifndef ") {
        return None;
    }
    let guard = first["#ifndef ".len()..].trim().split_ascii_whitespace().next()?.to_string();
    i += 1;
    while i < lines.len() && lines[i].trim().is_empty() {
        i += 1;
    }
    if i >= lines.len() {
        return None;
    }
    let second = lines[i].trim();
    if !second.starts_with("#define ") {
        return None;
    }
    let def_name = second["#define ".len()..].trim().split_ascii_whitespace().next().unwrap_or("");
    if def_name != guard {
        return None;
    }
    i += 1;
    let mut depth = 1i32;
    while i < lines.len() {
        let line = lines[i].trim();
        if line.starts_with("#if") && !line.starts_with("#ifdef") && !line.starts_with("#ifndef") {
            depth += 1;
        } else if line == "#endif" {
            depth -= 1;
            if depth == 0 {
                i += 1;
                while i < lines.len() && lines[i].trim().is_empty() {
                    i += 1;
                }
                if i < lines.len() {
                    return None;
                }
                return Some(guard);
            }
        } else if (line == "#else" || line.starts_with("#elif ")) && depth == 1 {
            return None;
        }
        i += 1;
    }
    None
}

/// Make path absolute without resolving symlinks (GCC behavior).
pub fn make_absolute(path: &Path) -> PathBuf {
    if path.is_absolute() {
        return path.to_path_buf();
    }
    std::env::current_dir()
        .unwrap_or_else(|_| PathBuf::from("."))
        .join(path)
}

/// Resolve include path using GCC search order. Results are cached.
pub fn resolve_include(
    path: &str,
    is_system: bool,
    current_file: &str,
    quote_paths: &[String],
    include_paths: &[String],
    system_include_paths: &[String],
    after_include_paths: &[String],
    cache: &mut FxHashMap<IncludeCacheKey, Option<PathBuf>>,
) -> Option<PathBuf> {
    let path = path.trim();
    if path.is_empty() {
        return None;
    }
    let current_dir = Path::new(current_file)
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .to_string_lossy()
        .to_string();
    let key: IncludeCacheKey = (path.to_string(), is_system, current_dir.clone());
    if let Some(cached) = cache.get(&key) {
        return cached.clone();
    }
    let result = resolve_include_uncached(
        path,
        is_system,
        current_file,
        quote_paths,
        include_paths,
        system_include_paths,
        after_include_paths,
    );
    cache.insert(key, result.clone());
    result
}

fn resolve_include_uncached(
    path: &str,
    is_system: bool,
    current_file: &str,
    quote_paths: &[String],
    include_paths: &[String],
    system_include_paths: &[String],
    after_include_paths: &[String],
) -> Option<PathBuf> {
    if path.starts_with('/') {
        let p = PathBuf::from(path);
        return if p.is_file() { Some(p) } else { None };
    }
    let try_dirs: Vec<String> = if is_system {
        include_paths
            .iter()
            .chain(system_include_paths.iter())
            .chain(after_include_paths.iter())
            .cloned()
            .collect()
    } else {
        let mut d = Vec::new();
        if let Some(parent) = Path::new(current_file).parent() {
            d.push(parent.to_string_lossy().to_string());
        }
        d.extend(quote_paths.iter().cloned());
        d.extend(include_paths.iter().cloned());
        d.extend(system_include_paths.iter().cloned());
        d.extend(after_include_paths.iter().cloned());
        d
    };
    for dir in &try_dirs {
        let candidate = Path::new(dir.as_str()).join(path);
        if candidate.is_file() {
            return Some(make_absolute(&candidate));
        }
    }
    None
}

pub fn max_include_depth() -> usize {
    MAX_INCLUDE_DEPTH
}
