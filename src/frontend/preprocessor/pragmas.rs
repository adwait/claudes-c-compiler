//! #pragma handling: once, pack, weak, redefine_extname, GCC visibility, push_macro, pop_macro.

use std::collections::HashSet;

use crate::common::fx_hash::FxHashMap;
use crate::frontend::preprocessor::macro_defs::MacroTable;

pub struct PragmaState<'a> {
    pub weak_pragmas: &'a mut Vec<(String, Option<String>)>,
    pub redefine_extname_pragmas: &'a mut Vec<(String, String)>,
    pub pragma_once_files: &'a mut HashSet<String>,
    pub asm_mode: bool,
    pub macro_table: &'a mut MacroTable,
    /// Current file path when processing #pragma once (set by pipeline).
    pub current_file: Option<String>,
}

/// Dispatch pragma and return synthetic token string to emit, or None.
/// Never emits pack/visibility tokens when asm_mode is true.
pub fn handle_pragma(state: &mut PragmaState<'_>, pragma_text: &str) -> Option<String> {
    let rest = pragma_text.trim();
    let (kind, rest) = split_pragma_kind(rest);
    match kind {
        "once" => {
            if let Some(ref path) = state.current_file {
                state.pragma_once_files.insert(path.clone());
            }
            None
        }
        "pack" => {
            if state.asm_mode {
                return None;
            }
            parse_pack(rest)
        }
        "weak" => {
            let parts: Vec<&str> = rest.split_ascii_whitespace().collect();
            if parts.is_empty() {
                return None;
            }
            let sym = parts[0].to_string();
            let tgt = if parts.len() >= 3 && parts[1] == "=" {
                Some(parts[2].to_string())
            } else {
                None
            };
            state.weak_pragmas.push((sym, tgt));
            None
        }
        "redefine_extname" => {
            let parts: Vec<&str> = rest.split_ascii_whitespace().collect();
            if parts.len() >= 2 {
                state.redefine_extname_pragmas.push((parts[0].to_string(), parts[1].to_string()));
            }
            None
        }
        "GCC" => {
            if state.asm_mode {
                return None;
            }
            if rest.trim_start().starts_with("visibility") {
                parse_visibility(rest.trim_start())
            } else {
                None
            }
        }
        "push_macro" => {
            if let Some(name) = parse_quoted_macro_name(rest) {
                if let Some(def) = state.macro_table.macros.get(&name) {
                    let body = def.body.clone();
                    state
                        .macro_table
                        .macros
                        .insert(format!("__ccc_saved_{}", name), def.clone());
                }
            }
            None
        }
        "pop_macro" => {
            if let Some(name) = parse_quoted_macro_name(rest) {
                let key = format!("__ccc_saved_{}", name);
                if let Some(saved) = state.macro_table.macros.remove(&key) {
                    state.macro_table.macros.insert(name, saved);
                }
            }
            None
        }
        _ => None,
    }
}

fn split_pragma_kind(rest: &str) -> (&str, &str) {
    let rest = rest.trim_start();
    let mut i = 0;
    while i < rest.len() && (rest.as_bytes()[i].is_ascii_alphanumeric() || rest.as_bytes()[i] == b'_') {
        i += 1;
    }
    let kind = &rest[..i];
    let rest = rest[i..].trim_start();
    (kind, rest)
}

fn parse_pack(rest: &str) -> Option<String> {
    let rest = rest.trim_start();
    if rest.is_empty() {
        return Some("__ccc_pack_reset ;".to_string());
    }
    if rest.starts_with('(') {
        let inner = rest[1..].trim_start();
        if inner.starts_with("push") {
            let inner = inner["push".len()..].trim_start();
            if inner.starts_with(',') {
                let n = inner[1..].trim_start().split_ascii_whitespace().next()?;
                return Some(format!("__ccc_pack_push_{} ;", n));
            }
            return Some("__ccc_pack_push_only ;".to_string());
        }
        if inner.starts_with("pop") {
            return Some("__ccc_pack_pop ;".to_string());
        }
        let n = inner.split_ascii_whitespace().next()?;
        return Some(format!("__ccc_pack_set_{} ;", n));
    }
    let n = rest.split_ascii_whitespace().next()?;
    Some(format!("__ccc_pack_set_{} ;", n))
}

fn parse_visibility(rest: &str) -> Option<String> {
    let rest = rest["visibility".len()..].trim_start();
    if rest.starts_with("push") {
        let inner = rest["push".len()..].trim_start();
        if inner.starts_with('(') {
            let v = inner[1..].trim_start().split_ascii_whitespace().next().unwrap_or("default");
            return Some(format!("__ccc_visibility_push_{} ;", v));
        }
    }
    if rest.starts_with("pop") {
        return Some("__ccc_visibility_pop ;".to_string());
    }
    None
}

fn parse_quoted_macro_name(rest: &str) -> Option<String> {
    let rest = rest.trim_start();
    if rest.starts_with("(\"") && rest.len() > 4 {
        let end = rest[2..].find('"')?;
        return Some(rest[2..2 + end].to_string());
    }
    None
}
