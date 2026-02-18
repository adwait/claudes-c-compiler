//! Include file resolution and guard detection.
//!
//! This module handles `#include` and `#include_next` directives with
//! GCC-compatible search order, include guard detection, and path caching.

// Allow dead code for methods kept for API completeness
#![allow(dead_code)]

use super::builtin_macros::{define_stdbool_macros, inject_stdarg_builtins};
use super::macro_defs::MacroTable;
use super::predefined_macros::default_system_include_paths;
use super::utils::{bytes_to_str, is_ident_cont, is_ident_start};
use crate::common::fx_hash::{FxHashMap, FxHashSet};
use std::borrow::Cow;
use std::path::{Path, PathBuf};

/// Maximum include depth to prevent infinite recursion.
pub const MAX_INCLUDE_DEPTH: usize = 200;

/// Include file resolver with caching.
pub struct IncludeResolver {
    /// -I paths (user include paths)
    pub include_paths: Vec<PathBuf>,
    /// -iquote paths (quote-only include paths)
    pub quote_include_paths: Vec<PathBuf>,
    /// -isystem paths (system include paths)
    pub system_include_paths: Vec<PathBuf>,
    /// -idirafter paths (searched last)
    pub after_include_paths: Vec<PathBuf>,
    /// Default system paths (/usr/include, etc.)
    pub default_system_paths: Vec<PathBuf>,
    /// Cache for resolved include paths
    include_cache: FxHashMap<(String, bool, String), Option<PathBuf>>,
    /// Files marked with #pragma once
    pub pragma_once_files: FxHashSet<PathBuf>,
    /// Detected include guards: path -> guard macro name
    pub include_guards: FxHashMap<PathBuf, String>,
}

impl IncludeResolver {
    pub fn new() -> Self {
        Self {
            include_paths: Vec::new(),
            quote_include_paths: Vec::new(),
            system_include_paths: Vec::new(),
            after_include_paths: Vec::new(),
            default_system_paths: default_system_include_paths(),
            include_cache: FxHashMap::default(),
            pragma_once_files: FxHashSet::default(),
            include_guards: FxHashMap::default(),
        }
    }

    /// Add a -I include path.
    pub fn add_include_path(&mut self, path: impl AsRef<Path>) {
        let p = path.as_ref().to_path_buf();
        if !self.include_paths.contains(&p) {
            self.include_paths.push(p);
        }
    }

    /// Add a -iquote include path.
    pub fn add_quote_include_path(&mut self, path: impl AsRef<Path>) {
        let p = path.as_ref().to_path_buf();
        if !self.quote_include_paths.contains(&p) {
            self.quote_include_paths.push(p);
        }
    }

    /// Add a -isystem include path.
    pub fn add_system_include_path(&mut self, path: impl AsRef<Path>) {
        let p = path.as_ref().to_path_buf();
        if !self.system_include_paths.contains(&p) {
            self.system_include_paths.push(p);
        }
    }

    /// Add a -idirafter include path.
    pub fn add_after_include_path(&mut self, path: impl AsRef<Path>) {
        let p = path.as_ref().to_path_buf();
        if !self.after_include_paths.contains(&p) {
            self.after_include_paths.push(p);
        }
    }

    // pf:requires:includes.resolve_include.path_not_empty
    // pf:ensures:includes.resolve_include.quoted_search_order
    // pf:ensures:includes.resolve_include.system_search_order
    // pf:ensures:includes.resolve_include.cached
    // pf:never:includes.resolve_include.never_canonicalize use make_absolute instead
    /// Resolve an include path.
    ///
    /// For quoted includes (`#include "file"`):
    ///   1. Directory of current file
    ///   2. Directory of original source file
    ///   3. -iquote paths
    ///   4. -I paths
    ///   5. -isystem paths
    ///   6. Default system paths
    ///   7. -idirafter paths
    ///
    /// For system includes (`#include <file>`):
    ///   1. -I paths
    ///   2. -isystem paths
    ///   3. Default system paths
    ///   4. -idirafter paths
    pub fn resolve(
        &mut self,
        include_path: &str,
        is_system: bool,
        current_file: &str,
        source_file: &str,
    ) -> Option<PathBuf> {
        if include_path.is_empty() {
            return None;
        }

        // Check cache
        let current_dir = Path::new(current_file)
            .parent()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default();

        let cache_key = (include_path.to_string(), is_system, current_dir.clone());

        if let Some(cached) = self.include_cache.get(&cache_key) {
            return cached.clone();
        }

        let result = self.resolve_uncached(include_path, is_system, current_file, source_file);
        self.include_cache.insert(cache_key, result.clone());
        result
    }

    fn resolve_uncached(
        &self,
        include_path: &str,
        is_system: bool,
        current_file: &str,
        source_file: &str,
    ) -> Option<PathBuf> {
        // For quoted includes, search current and source directories first
        if !is_system {
            // 1. Directory of current file
            if let Some(parent) = Path::new(current_file).parent() {
                let candidate = parent.join(include_path);
                if candidate.exists() {
                    return Some(make_absolute(&candidate));
                }
            }

            // 2. Directory of original source file
            if current_file != source_file {
                if let Some(parent) = Path::new(source_file).parent() {
                    let candidate = parent.join(include_path);
                    if candidate.exists() {
                        return Some(make_absolute(&candidate));
                    }
                }
            }

            // 3. -iquote paths
            for dir in &self.quote_include_paths {
                let candidate = dir.join(include_path);
                if candidate.exists() {
                    return Some(make_absolute(&candidate));
                }
            }
        }

        // 4. -I paths
        for dir in &self.include_paths {
            let candidate = dir.join(include_path);
            if candidate.exists() {
                return Some(make_absolute(&candidate));
            }
        }

        // 5. -isystem paths
        for dir in &self.system_include_paths {
            let candidate = dir.join(include_path);
            if candidate.exists() {
                return Some(make_absolute(&candidate));
            }
        }

        // 6. Default system paths
        for dir in &self.default_system_paths {
            let candidate = dir.join(include_path);
            if candidate.exists() {
                return Some(make_absolute(&candidate));
            }
        }

        // 7. -idirafter paths
        for dir in &self.after_include_paths {
            let candidate = dir.join(include_path);
            if candidate.exists() {
                return Some(make_absolute(&candidate));
            }
        }

        None
    }

    /// Resolve #include_next starting from the path after current_dir.
    pub fn resolve_next(
        &mut self,
        include_path: &str,
        current_file: &str,
        source_file: &str,
    ) -> Option<PathBuf> {
        if include_path.is_empty() {
            return None;
        }

        // Find which search path contains the current file
        let current_dir = Path::new(current_file).parent()?;
        let current_abs = make_absolute(current_dir);

        // Collect all search paths in order
        let mut all_paths: Vec<&PathBuf> = Vec::new();
        all_paths.extend(self.include_paths.iter());
        all_paths.extend(self.system_include_paths.iter());
        all_paths.extend(self.default_system_paths.iter());
        all_paths.extend(self.after_include_paths.iter());

        // Find the index of the current directory in search paths
        let mut start_after = 0;
        for (i, dir) in all_paths.iter().enumerate() {
            let dir_abs = make_absolute(dir);
            if dir_abs == current_abs {
                start_after = i + 1;
                break;
            }
        }

        // Search starting from the next path
        for dir in &all_paths[start_after..] {
            let candidate = dir.join(include_path);
            if candidate.exists() {
                return Some(make_absolute(&candidate));
            }
        }

        // Fall back to regular include if not found in search paths
        self.resolve(include_path, true, current_file, source_file)
    }

    /// Check if a file should be skipped due to #pragma once or include guard.
    pub fn should_skip_file(&self, path: &Path, macros: &MacroTable) -> bool {
        // Check #pragma once
        if self.pragma_once_files.contains(path) {
            return true;
        }

        // Check include guard
        if let Some(guard) = self.include_guards.get(path) {
            if macros.is_defined(guard) {
                return true;
            }
        }

        false
    }

    /// Mark a file as having #pragma once.
    pub fn mark_pragma_once(&mut self, path: &Path) {
        self.pragma_once_files.insert(path.to_path_buf());
    }

    /// Record a detected include guard.
    pub fn record_include_guard(&mut self, path: &Path, guard: &str) {
        self.include_guards
            .insert(path.to_path_buf(), guard.to_string());
    }

    /// Check if an include file exists (for __has_include).
    pub fn file_exists(&mut self, path: &str, is_system: bool) -> bool {
        // Use a dummy current/source file for checking existence
        self.resolve(path, is_system, "", "").is_some()
    }
}

impl Default for IncludeResolver {
    fn default() -> Self {
        Self::new()
    }
}

/// Make a path absolute without resolving symlinks.
/// This matches GCC behavior where search is relative to symlink location.
pub fn make_absolute(path: &Path) -> PathBuf {
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .map(|cwd| cwd.join(path))
            .unwrap_or_else(|_| path.to_path_buf())
    }
}

// pf:ensures:includes.detect_include_guard.pattern detects #ifndef GUARD / #define GUARD / #endif
// pf:ensures:includes.detect_include_guard.conservative returns None for complex cases
// pf:never:includes.detect_include_guard.never_false_positive must match exact pattern
/// Detect include guard pattern in a header file.
///
/// Returns the guard macro name if the file follows the pattern:
/// ```c
/// #ifndef GUARD_MACRO
/// #define GUARD_MACRO
/// ...
/// #endif
/// ```
///
/// Returns None for:
/// - Files with #else/#elif at outermost level
/// - Files with code before #ifndef
/// - Files with content after #endif
/// - Files with multiple top-level #ifndef
pub fn detect_include_guard(source: &str) -> Option<String> {
    let lines: Vec<&str> = source.lines().collect();
    if lines.is_empty() {
        return None;
    }

    let mut i = 0;

    // Skip leading whitespace/comments/blank lines
    while i < lines.len() {
        let trimmed = lines[i].trim();
        if trimmed.is_empty() || trimmed.starts_with("//") {
            i += 1;
            continue;
        }
        // Skip block comments at start
        if trimmed.starts_with("/*") {
            // Find end of block comment
            while i < lines.len() && !lines[i].contains("*/") {
                i += 1;
            }
            i += 1;
            continue;
        }
        break;
    }

    if i >= lines.len() {
        return None;
    }

    // First directive must be #ifndef GUARD
    let first_directive = lines[i].trim();
    if !first_directive.starts_with("#ifndef") && !first_directive.starts_with("# ifndef") {
        return None;
    }

    // Extract guard name from #ifndef
    let guard_name = extract_ifndef_guard(first_directive)?;
    i += 1;

    // Skip whitespace
    while i < lines.len() && lines[i].trim().is_empty() {
        i += 1;
    }

    if i >= lines.len() {
        return None;
    }

    // Next directive must be #define GUARD (same name)
    let second_directive = lines[i].trim();
    if !second_directive.starts_with("#define") && !second_directive.starts_with("# define") {
        return None;
    }

    let defined_name = extract_define_name(second_directive)?;
    if defined_name != guard_name {
        return None;
    }

    // Now scan for the matching #endif
    // Track nesting depth and check for #else/#elif at depth 1
    let mut depth = 1;
    i += 1;

    while i < lines.len() {
        let trimmed = lines[i].trim();

        // Check for conditional directives
        if trimmed.starts_with('#') || trimmed.starts_with("# ") {
            let directive = extract_directive_name(trimmed);

            match directive.as_str() {
                "if" | "ifdef" | "ifndef" => {
                    depth += 1;
                }
                "endif" => {
                    depth -= 1;
                    if depth == 0 {
                        // Found the closing #endif
                        // Check that nothing significant follows
                        i += 1;
                        while i < lines.len() {
                            let remaining = lines[i].trim();
                            if !remaining.is_empty()
                                && !remaining.starts_with("//")
                                && !remaining.starts_with("/*")
                            {
                                // Content after #endif - not a simple guard
                                return None;
                            }
                            i += 1;
                        }
                        return Some(guard_name);
                    }
                }
                "else" | "elif" | "elifdef" | "elifndef" => {
                    if depth == 1 {
                        // #else/#elif at outermost level - not a simple guard
                        return None;
                    }
                }
                _ => {}
            }
        }

        i += 1;
    }

    // Reached end without finding matching #endif
    None
}

/// Extract guard name from #ifndef directive.
fn extract_ifndef_guard(line: &str) -> Option<String> {
    let bytes = line.as_bytes();
    let mut i = 0;

    // Skip #
    while i < bytes.len() && bytes[i] == b'#' {
        i += 1;
    }
    // Skip whitespace
    while i < bytes.len() && bytes[i].is_ascii_whitespace() {
        i += 1;
    }
    // Skip "ifndef"
    if !bytes[i..].starts_with(b"ifndef") {
        return None;
    }
    i += 6;
    // Skip whitespace
    while i < bytes.len() && bytes[i].is_ascii_whitespace() {
        i += 1;
    }
    // Get identifier
    if i >= bytes.len() || !is_ident_start(bytes[i]) {
        return None;
    }
    let start = i;
    while i < bytes.len() && is_ident_cont(bytes[i], false) {
        i += 1;
    }
    Some(bytes_to_str(&bytes[start..i]).to_string())
}

/// Extract name from #define directive.
fn extract_define_name(line: &str) -> Option<String> {
    let bytes = line.as_bytes();
    let mut i = 0;

    // Skip #
    while i < bytes.len() && bytes[i] == b'#' {
        i += 1;
    }
    // Skip whitespace
    while i < bytes.len() && bytes[i].is_ascii_whitespace() {
        i += 1;
    }
    // Skip "define"
    if !bytes[i..].starts_with(b"define") {
        return None;
    }
    i += 6;
    // Skip whitespace
    while i < bytes.len() && bytes[i].is_ascii_whitespace() {
        i += 1;
    }
    // Get identifier
    if i >= bytes.len() || !is_ident_start(bytes[i]) {
        return None;
    }
    let start = i;
    while i < bytes.len() && is_ident_cont(bytes[i], false) {
        i += 1;
    }
    Some(bytes_to_str(&bytes[start..i]).to_string())
}

/// Extract directive name from a directive line.
fn extract_directive_name(line: &str) -> String {
    let bytes = line.as_bytes();
    let mut i = 0;

    // Skip #
    while i < bytes.len() && bytes[i] == b'#' {
        i += 1;
    }
    // Skip whitespace
    while i < bytes.len() && bytes[i].is_ascii_whitespace() {
        i += 1;
    }
    // Get identifier
    if i >= bytes.len() || !is_ident_start(bytes[i]) {
        return String::new();
    }
    let start = i;
    while i < bytes.len() && is_ident_cont(bytes[i], false) {
        i += 1;
    }
    bytes_to_str(&bytes[start..i]).to_string()
}

/// Normalize a computed include path (strip spaces from macro-expanded paths).
pub fn normalize_include_path(path: &str) -> Cow<'_, str> {
    if path.contains(' ') {
        Cow::Owned(path.replace(' ', ""))
    } else {
        Cow::Borrowed(path)
    }
}

/// Inject builtin macros when certain headers are included.
pub fn inject_header_builtins(header: &str, macros: &mut MacroTable) {
    match header {
        "stdarg.h" | "cstdarg" => {
            inject_stdarg_builtins(macros);
        }
        "stdbool.h" => {
            define_stdbool_macros(macros);
        }
        "iso646.h" | "ciso646" => {
            // Alternative operator representations
            macros.define("and", "&&");
            macros.define("and_eq", "&=");
            macros.define("bitand", "&");
            macros.define("bitor", "|");
            macros.define("compl", "~");
            macros.define("not", "!");
            macros.define("not_eq", "!=");
            macros.define("or", "||");
            macros.define("or_eq", "|=");
            macros.define("xor", "^");
            macros.define("xor_eq", "^=");
        }
        _ => {}
    }
}

/// Get fallback content for standard headers when not found on disk.
pub fn get_fallback_header(header: &str) -> Option<&'static str> {
    match header {
        "stdio.h" => Some(
            "typedef struct _IO_FILE FILE;\n\
             extern FILE *stdin;\n\
             extern FILE *stdout;\n\
             extern FILE *stderr;\n",
        ),
        "errno.h" => Some("extern int errno;\n"),
        "complex.h" => Some(
            "_Complex double creal(_Complex double);\n\
             _Complex float crealf(_Complex float);\n\
             _Complex long double creall(_Complex long double);\n\
             _Complex double cimag(_Complex double);\n\
             _Complex float cimagf(_Complex float);\n\
             _Complex long double cimagl(_Complex long double);\n\
             _Complex double conj(_Complex double);\n\
             _Complex float conjf(_Complex float);\n\
             _Complex long double conjl(_Complex long double);\n\
             double cabs(_Complex double);\n\
             float cabsf(_Complex float);\n\
             double carg(_Complex double);\n\
             float cargf(_Complex float);\n",
        ),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_detect_include_guard_simple() {
        let source = r#"
#ifndef MY_HEADER_H
#define MY_HEADER_H

int foo(void);

#endif
"#;
        assert_eq!(
            detect_include_guard(source),
            Some("MY_HEADER_H".to_string())
        );
    }

    #[test]
    fn test_detect_include_guard_with_comments() {
        let source = r#"/* Copyright notice */
// Another comment

#ifndef _GUARD_
#define _GUARD_

void bar(void);

#endif // _GUARD_
"#;
        assert_eq!(detect_include_guard(source), Some("_GUARD_".to_string()));
    }

    #[test]
    fn test_detect_include_guard_with_else() {
        let source = r#"
#ifndef MY_HEADER_H
#define MY_HEADER_H

#ifdef FOO
int foo;
#else
int bar;
#endif

#endif
"#;
        // Nested #else is OK
        assert_eq!(
            detect_include_guard(source),
            Some("MY_HEADER_H".to_string())
        );
    }

    #[test]
    fn test_detect_include_guard_with_toplevel_else() {
        let source = r#"
#ifndef MY_HEADER_H
#define MY_HEADER_H

#else

#endif
"#;
        // Top-level #else is not OK
        assert_eq!(detect_include_guard(source), None);
    }

    #[test]
    fn test_detect_include_guard_with_content_after() {
        let source = r#"
#ifndef MY_HEADER_H
#define MY_HEADER_H

int foo(void);

#endif

// This is OK
"#;
        // Comments after #endif are OK
        assert_eq!(
            detect_include_guard(source),
            Some("MY_HEADER_H".to_string())
        );
    }

    #[test]
    fn test_detect_include_guard_code_after() {
        let source = r#"
#ifndef MY_HEADER_H
#define MY_HEADER_H

int foo(void);

#endif

int stray_code;
"#;
        // Code after #endif is not OK
        assert_eq!(detect_include_guard(source), None);
    }

    #[test]
    fn test_detect_include_guard_no_guard() {
        let source = "int main(void) { return 0; }";
        assert_eq!(detect_include_guard(source), None);
    }

    #[test]
    fn test_detect_include_guard_mismatched() {
        let source = r#"
#ifndef MY_HEADER_H
#define OTHER_MACRO

#endif
"#;
        // Guard name doesn't match define
        assert_eq!(detect_include_guard(source), None);
    }

    #[test]
    fn test_normalize_include_path() {
        assert_eq!(normalize_include_path("stdio.h").as_ref(), "stdio.h");
        assert_eq!(normalize_include_path("my header.h").as_ref(), "myheader.h");
        assert_eq!(
            normalize_include_path("path / to / file.h").as_ref(),
            "path/to/file.h"
        );
    }

    #[test]
    fn test_make_absolute() {
        let rel = Path::new("foo/bar.h");
        let abs = make_absolute(rel);
        assert!(abs.is_absolute());
        assert!(abs.to_string_lossy().ends_with("foo/bar.h"));

        let already_abs = Path::new("/usr/include/stdio.h");
        let abs2 = make_absolute(already_abs);
        assert_eq!(abs2, already_abs);
    }

    #[test]
    fn test_include_resolver_new() {
        let resolver = IncludeResolver::new();
        assert!(resolver.include_paths.is_empty());
        assert!(resolver.quote_include_paths.is_empty());
    }

    #[test]
    fn test_add_paths() {
        let mut resolver = IncludeResolver::new();
        resolver.add_include_path("/usr/include");
        resolver.add_quote_include_path("/my/project");
        resolver.add_system_include_path("/usr/local/include");
        resolver.add_after_include_path("/opt/include");

        assert_eq!(resolver.include_paths.len(), 1);
        assert_eq!(resolver.quote_include_paths.len(), 1);
        assert_eq!(resolver.system_include_paths.len(), 1);
        assert_eq!(resolver.after_include_paths.len(), 1);

        // Adding same path again should not duplicate
        resolver.add_include_path("/usr/include");
        assert_eq!(resolver.include_paths.len(), 1);
    }
}
