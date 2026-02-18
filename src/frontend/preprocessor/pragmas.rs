//! Pragma handling for the preprocessor.
//!
//! This module implements handlers for various `#pragma` directives:
//! - `#pragma once` - marks file to prevent re-inclusion
//! - `#pragma pack` - struct packing control
//! - `#pragma push_macro` / `#pragma pop_macro` - macro save/restore
//! - `#pragma weak` - weak symbol declaration
//! - `#pragma redefine_extname` - external name redirection
//! - `#pragma GCC visibility` - symbol visibility control

use super::macro_defs::{MacroDef, MacroTable};
use super::utils::{bytes_to_str, is_ident_cont, is_ident_start};
use std::collections::HashMap;

/// Result of handling a pragma directive.
pub struct PragmaResult {
    /// Synthetic token to emit (if any), e.g., "__ccc_pack_set_4 ;"
    pub synthetic_token: Option<String>,
    /// Whether this is #pragma once
    pub is_pragma_once: bool,
}

impl PragmaResult {
    pub fn none() -> Self {
        Self {
            synthetic_token: None,
            is_pragma_once: false,
        }
    }

    pub fn once() -> Self {
        Self {
            synthetic_token: None,
            is_pragma_once: true,
        }
    }

    pub fn token(token: String) -> Self {
        Self {
            synthetic_token: Some(token),
            is_pragma_once: false,
        }
    }
}

/// Stack for push_macro/pop_macro support.
pub struct MacroSaveStack {
    stack: HashMap<String, Vec<Option<MacroDef>>>,
}

impl MacroSaveStack {
    pub fn new() -> Self {
        Self {
            stack: HashMap::new(),
        }
    }

    /// Push the current definition of a macro onto the save stack.
    pub fn push(&mut self, name: &str, macros: &MacroTable) {
        let def = macros.get(name).cloned();
        self.stack.entry(name.to_string()).or_default().push(def);
    }

    /// Pop a saved definition and restore it.
    pub fn pop(&mut self, name: &str, macros: &mut MacroTable) {
        if let Some(stack) = self.stack.get_mut(name) {
            if let Some(saved) = stack.pop() {
                match saved {
                    Some(def) => macros.define_macro(def),
                    None => macros.undefine(name),
                }
            }
        }
    }
}

impl Default for MacroSaveStack {
    fn default() -> Self {
        Self::new()
    }
}

/// Storage for pragma side-effects.
pub struct PragmaState {
    /// #pragma weak declarations: (symbol, optional alias)
    pub weak_pragmas: Vec<(String, Option<String>)>,
    /// #pragma redefine_extname: (old_name, new_name)
    pub redefine_extname_pragmas: Vec<(String, String)>,
    /// Macro save stack for push_macro/pop_macro
    pub macro_save_stack: MacroSaveStack,
    /// Whether we're in assembly mode (suppresses pack/visibility tokens)
    pub asm_mode: bool,
}

impl PragmaState {
    pub fn new() -> Self {
        Self {
            weak_pragmas: Vec::new(),
            redefine_extname_pragmas: Vec::new(),
            macro_save_stack: MacroSaveStack::new(),
            asm_mode: false,
        }
    }
}

impl Default for PragmaState {
    fn default() -> Self {
        Self::new()
    }
}

// pf:ensures:pragmas.handle_pragma.once_recorded
// pf:ensures:pragmas.handle_pragma.pack_emits_token
// pf:ensures:pragmas.handle_pragma.weak_recorded
// pf:ensures:pragmas.handle_pragma.unknown_ignored
// pf:never:pragmas.handle_pragma.never_emit_in_asm_mode
/// Handle a #pragma directive.
///
/// Returns a PragmaResult with synthetic tokens to emit or flags.
pub fn handle_pragma(
    pragma_text: &str,
    macros: &mut MacroTable,
    state: &mut PragmaState,
) -> PragmaResult {
    let trimmed = pragma_text.trim();

    // Parse pragma name
    let bytes = trimmed.as_bytes();
    let mut i = 0;

    // Skip whitespace
    while i < bytes.len() && bytes[i].is_ascii_whitespace() {
        i += 1;
    }

    // Get pragma name
    if i >= bytes.len() {
        return PragmaResult::none();
    }

    // Check for "GCC" prefix
    if bytes[i..].starts_with(b"GCC") {
        i += 3;
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        return handle_gcc_pragma(&trimmed[i..], macros, state);
    }

    // Check for "STDC" prefix (ignored)
    if bytes[i..].starts_with(b"STDC") {
        return PragmaResult::none();
    }

    let name_start = i;
    while i < bytes.len() && is_ident_cont(bytes[i], false) {
        i += 1;
    }
    let name = bytes_to_str(&bytes[name_start..i]);

    // Skip whitespace after name
    while i < bytes.len() && bytes[i].is_ascii_whitespace() {
        i += 1;
    }

    let args = if i < bytes.len() { &trimmed[i..] } else { "" };

    match name {
        "once" => PragmaResult::once(),
        "pack" => handle_pack_pragma(args, state.asm_mode),
        "push_macro" => {
            handle_push_macro(args, macros, &mut state.macro_save_stack);
            PragmaResult::none()
        }
        "pop_macro" => {
            handle_pop_macro(args, macros, &mut state.macro_save_stack);
            PragmaResult::none()
        }
        "weak" => {
            handle_weak_pragma(args, &mut state.weak_pragmas);
            PragmaResult::none()
        }
        "redefine_extname" => {
            handle_redefine_extname(args, &mut state.redefine_extname_pragmas);
            PragmaResult::none()
        }
        "message" | "warning" | "error" => {
            // These are handled at a higher level if needed
            PragmaResult::none()
        }
        _ => {
            // Unknown pragma - silently ignored
            PragmaResult::none()
        }
    }
}

/// Handle #pragma GCC ... directives.
fn handle_gcc_pragma(
    text: &str,
    _macros: &mut MacroTable,
    state: &mut PragmaState,
) -> PragmaResult {
    let bytes = text.as_bytes();
    let mut i = 0;

    // Get directive name
    while i < bytes.len() && bytes[i].is_ascii_whitespace() {
        i += 1;
    }

    if i >= bytes.len() {
        return PragmaResult::none();
    }

    let name_start = i;
    while i < bytes.len() && is_ident_cont(bytes[i], false) {
        i += 1;
    }
    let name = bytes_to_str(&bytes[name_start..i]);

    // Skip whitespace after name
    while i < bytes.len() && bytes[i].is_ascii_whitespace() {
        i += 1;
    }

    let args = if i < bytes.len() { &text[i..] } else { "" };

    match name {
        "visibility" => handle_visibility_pragma(args, state.asm_mode),
        "diagnostic" | "system_header" | "poison" | "dependency" => {
            // These are recognized but have no effect in our implementation
            PragmaResult::none()
        }
        _ => PragmaResult::none(),
    }
}

/// Handle #pragma pack directives.
fn handle_pack_pragma(args: &str, asm_mode: bool) -> PragmaResult {
    if asm_mode {
        // Suppress pack tokens in assembly mode
        return PragmaResult::none();
    }

    let args = args.trim();

    // #pragma pack() - reset to default
    if args == "()" {
        return PragmaResult::token("__ccc_pack_reset ;".to_string());
    }

    // #pragma pack(N)
    if args.starts_with('(') && args.ends_with(')') {
        let inner = args[1..args.len() - 1].trim();

        // #pragma pack(push) or #pragma pack(pop)
        if inner == "push" {
            return PragmaResult::token("__ccc_pack_push_only ;".to_string());
        }
        if inner == "pop" {
            return PragmaResult::token("__ccc_pack_pop ;".to_string());
        }

        // #pragma pack(push, N) or #pragma pack(pop, N)
        if inner.starts_with("push") {
            let rest = inner[4..].trim();
            if rest.starts_with(',') {
                let n = rest[1..].trim();
                if let Ok(val) = n.parse::<u32>() {
                    return PragmaResult::token(format!("__ccc_pack_push_{} ;", val));
                }
            }
            // #pragma pack(push) without value
            return PragmaResult::token("__ccc_pack_push_only ;".to_string());
        }
        if inner.starts_with("pop") {
            return PragmaResult::token("__ccc_pack_pop ;".to_string());
        }

        // #pragma pack(N) - just a number
        if let Ok(val) = inner.parse::<u32>() {
            return PragmaResult::token(format!("__ccc_pack_set_{} ;", val));
        }
    }

    PragmaResult::none()
}

/// Handle #pragma push_macro("name").
fn handle_push_macro(args: &str, macros: &MacroTable, save_stack: &mut MacroSaveStack) {
    if let Some(name) = extract_quoted_arg(args) {
        save_stack.push(&name, macros);
    }
}

/// Handle #pragma pop_macro("name").
fn handle_pop_macro(args: &str, macros: &mut MacroTable, save_stack: &mut MacroSaveStack) {
    if let Some(name) = extract_quoted_arg(args) {
        save_stack.pop(&name, macros);
    }
}

/// Handle #pragma weak symbol or #pragma weak symbol = alias.
fn handle_weak_pragma(args: &str, weak_pragmas: &mut Vec<(String, Option<String>)>) {
    let args = args.trim();
    let bytes = args.as_bytes();
    let mut i = 0;

    // Get symbol name
    if i >= bytes.len() || !is_ident_start(bytes[i]) {
        return;
    }
    let sym_start = i;
    while i < bytes.len() && is_ident_cont(bytes[i], false) {
        i += 1;
    }
    let symbol = bytes_to_str(&bytes[sym_start..i]).to_string();

    // Skip whitespace
    while i < bytes.len() && bytes[i].is_ascii_whitespace() {
        i += 1;
    }

    // Check for = alias
    if i < bytes.len() && bytes[i] == b'=' {
        i += 1;
        // Skip whitespace
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        // Get alias name
        if i < bytes.len() && is_ident_start(bytes[i]) {
            let alias_start = i;
            while i < bytes.len() && is_ident_cont(bytes[i], false) {
                i += 1;
            }
            let alias = bytes_to_str(&bytes[alias_start..i]).to_string();
            weak_pragmas.push((symbol, Some(alias)));
            return;
        }
    }

    weak_pragmas.push((symbol, None));
}

/// Handle #pragma redefine_extname old new.
fn handle_redefine_extname(args: &str, extname_pragmas: &mut Vec<(String, String)>) {
    let args = args.trim();
    let bytes = args.as_bytes();
    let mut i = 0;

    // Get old name
    if i >= bytes.len() || !is_ident_start(bytes[i]) {
        return;
    }
    let old_start = i;
    while i < bytes.len() && is_ident_cont(bytes[i], false) {
        i += 1;
    }
    let old_name = bytes_to_str(&bytes[old_start..i]).to_string();

    // Skip whitespace
    while i < bytes.len() && bytes[i].is_ascii_whitespace() {
        i += 1;
    }

    // Get new name
    if i >= bytes.len() || !is_ident_start(bytes[i]) {
        return;
    }
    let new_start = i;
    while i < bytes.len() && is_ident_cont(bytes[i], false) {
        i += 1;
    }
    let new_name = bytes_to_str(&bytes[new_start..i]).to_string();

    extname_pragmas.push((old_name, new_name));
}

/// Handle #pragma GCC visibility push(V) or #pragma GCC visibility pop.
fn handle_visibility_pragma(args: &str, asm_mode: bool) -> PragmaResult {
    if asm_mode {
        // Suppress visibility tokens in assembly mode
        return PragmaResult::none();
    }

    let args = args.trim();

    if args == "pop" {
        return PragmaResult::token("__ccc_visibility_pop ;".to_string());
    }

    if args.starts_with("push") {
        let rest = args[4..].trim();
        if rest.starts_with('(') && rest.ends_with(')') {
            let vis = rest[1..rest.len() - 1].trim();
            match vis {
                "default" | "hidden" | "internal" | "protected" => {
                    return PragmaResult::token(format!("__ccc_visibility_push_{} ;", vis));
                }
                _ => {}
            }
        }
    }

    PragmaResult::none()
}

/// Extract a quoted string argument like ("name").
fn extract_quoted_arg(args: &str) -> Option<String> {
    let args = args.trim();
    if !args.starts_with('(') || !args.ends_with(')') {
        return None;
    }
    let inner = args[1..args.len() - 1].trim();
    if !inner.starts_with('"') || !inner.ends_with('"') {
        return None;
    }
    Some(inner[1..inner.len() - 1].to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_pragma_once() {
        let mut macros = MacroTable::new();
        let mut state = PragmaState::new();
        let result = handle_pragma("once", &mut macros, &mut state);
        assert!(result.is_pragma_once);
        assert!(result.synthetic_token.is_none());
    }

    #[test]
    fn test_pragma_pack_set() {
        let mut macros = MacroTable::new();
        let mut state = PragmaState::new();
        let result = handle_pragma("pack(4)", &mut macros, &mut state);
        assert_eq!(
            result.synthetic_token,
            Some("__ccc_pack_set_4 ;".to_string())
        );
    }

    #[test]
    fn test_pragma_pack_reset() {
        let mut macros = MacroTable::new();
        let mut state = PragmaState::new();
        let result = handle_pragma("pack()", &mut macros, &mut state);
        assert_eq!(
            result.synthetic_token,
            Some("__ccc_pack_reset ;".to_string())
        );
    }

    #[test]
    fn test_pragma_pack_push_pop() {
        let mut macros = MacroTable::new();
        let mut state = PragmaState::new();

        let result = handle_pragma("pack(push, 1)", &mut macros, &mut state);
        assert_eq!(
            result.synthetic_token,
            Some("__ccc_pack_push_1 ;".to_string())
        );

        let result = handle_pragma("pack(pop)", &mut macros, &mut state);
        assert_eq!(result.synthetic_token, Some("__ccc_pack_pop ;".to_string()));
    }

    #[test]
    fn test_pragma_pack_in_asm_mode() {
        let mut macros = MacroTable::new();
        let mut state = PragmaState::new();
        state.asm_mode = true;

        let result = handle_pragma("pack(4)", &mut macros, &mut state);
        assert!(result.synthetic_token.is_none());
    }

    #[test]
    fn test_pragma_weak() {
        let mut macros = MacroTable::new();
        let mut state = PragmaState::new();

        handle_pragma("weak foo", &mut macros, &mut state);
        assert_eq!(state.weak_pragmas.len(), 1);
        assert_eq!(state.weak_pragmas[0], ("foo".to_string(), None));

        handle_pragma("weak bar = baz", &mut macros, &mut state);
        assert_eq!(state.weak_pragmas.len(), 2);
        assert_eq!(
            state.weak_pragmas[1],
            ("bar".to_string(), Some("baz".to_string()))
        );
    }

    #[test]
    fn test_pragma_redefine_extname() {
        let mut macros = MacroTable::new();
        let mut state = PragmaState::new();

        handle_pragma(
            "redefine_extname old_name new_name",
            &mut macros,
            &mut state,
        );
        assert_eq!(state.redefine_extname_pragmas.len(), 1);
        assert_eq!(
            state.redefine_extname_pragmas[0],
            ("old_name".to_string(), "new_name".to_string())
        );
    }

    #[test]
    fn test_pragma_push_pop_macro() {
        let mut macros = MacroTable::new();
        macros.define("FOO", "42");

        let mut state = PragmaState::new();

        // Push current definition
        handle_pragma("push_macro(\"FOO\")", &mut macros, &mut state);
        assert!(macros.is_defined("FOO"));

        // Change the definition
        macros.define("FOO", "100");
        assert_eq!(macros.get("FOO").unwrap().body, "100");

        // Pop restores original
        handle_pragma("pop_macro(\"FOO\")", &mut macros, &mut state);
        assert_eq!(macros.get("FOO").unwrap().body, "42");
    }

    #[test]
    fn test_pragma_gcc_visibility() {
        let mut macros = MacroTable::new();
        let mut state = PragmaState::new();

        let result = handle_pragma("GCC visibility push(hidden)", &mut macros, &mut state);
        assert_eq!(
            result.synthetic_token,
            Some("__ccc_visibility_push_hidden ;".to_string())
        );

        let result = handle_pragma("GCC visibility pop", &mut macros, &mut state);
        assert_eq!(
            result.synthetic_token,
            Some("__ccc_visibility_pop ;".to_string())
        );
    }

    #[test]
    fn test_pragma_unknown_ignored() {
        let mut macros = MacroTable::new();
        let mut state = PragmaState::new();

        let result = handle_pragma("some_unknown_pragma(args)", &mut macros, &mut state);
        assert!(result.synthetic_token.is_none());
        assert!(!result.is_pragma_once);
    }

    #[test]
    fn test_extract_quoted_arg() {
        assert_eq!(extract_quoted_arg("(\"foo\")"), Some("foo".to_string()));
        assert_eq!(extract_quoted_arg("( \"bar\" )"), Some("bar".to_string()));
        assert_eq!(extract_quoted_arg("foo"), None);
        assert_eq!(extract_quoted_arg("(foo)"), None);
    }
}
