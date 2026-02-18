//! Macro definitions and expansion logic.
//!
//! This module implements the C11 macro expansion algorithm (sections 6.10.3-6.10.3.4):
//! - Object-like macro expansion
//! - Function-like macro expansion with argument substitution
//! - Stringification (`#`) and token pasting (`##`) operators
//! - Recursive expansion prevention via blue-paint markers
//! - `__VA_ARGS__` and GNU variadic extensions

// Allow dead code for methods and functions kept for API completeness
#![allow(dead_code)]

use super::utils::{
    bytes_to_str, is_ident_cont, is_ident_start, skip_char_literal, skip_string_literal,
    stringify_escape, would_paste_tokens, BLUE_PAINT_MARKER, PASTE_PROTECT_END,
    PASTE_PROTECT_START,
};
use crate::common::fx_hash::{FxHashMap, FxHashSet};
use std::cell::Cell;

/// A macro definition.
#[derive(Debug, Clone)]
pub struct MacroDef {
    pub name: String,
    pub is_function_like: bool,
    pub params: Vec<String>,
    pub is_variadic: bool,
    pub has_named_variadic: bool, // GNU extension: `args...`
    pub body: String,
}

impl MacroDef {
    /// Create a new object-like macro.
    pub fn object(name: &str, body: &str) -> Self {
        Self {
            name: name.to_string(),
            is_function_like: false,
            params: Vec::new(),
            is_variadic: false,
            has_named_variadic: false,
            body: body.to_string(),
        }
    }

    /// Create a new function-like macro.
    pub fn function(name: &str, params: Vec<String>, body: &str, is_variadic: bool) -> Self {
        Self {
            name: name.to_string(),
            is_function_like: true,
            params,
            is_variadic,
            has_named_variadic: false,
            body: body.to_string(),
        }
    }
}

/// The macro table containing all defined macros.
pub struct MacroTable {
    macros: FxHashMap<String, MacroDef>,
    /// Current line number for `__LINE__` expansion (1-based).
    line: Cell<usize>,
    /// Counter for `__COUNTER__` expansion.
    counter: Cell<usize>,
    /// Whether we're in assembly preprocessing mode.
    pub asm_mode: bool,
}

impl MacroTable {
    pub fn new() -> Self {
        Self {
            macros: FxHashMap::default(),
            line: Cell::new(1),
            counter: Cell::new(0),
            asm_mode: false,
        }
    }

    /// Define an object-like macro.
    pub fn define(&mut self, name: &str, body: &str) {
        self.macros
            .insert(name.to_string(), MacroDef::object(name, body));
    }

    /// Define a function-like macro.
    pub fn define_function(
        &mut self,
        name: &str,
        params: Vec<String>,
        body: &str,
        is_variadic: bool,
    ) {
        self.macros.insert(
            name.to_string(),
            MacroDef::function(name, params, body, is_variadic),
        );
    }

    /// Define a macro from a MacroDef.
    pub fn define_macro(&mut self, def: MacroDef) {
        self.macros.insert(def.name.clone(), def);
    }

    /// Undefine a macro.
    pub fn undefine(&mut self, name: &str) {
        self.macros.remove(name);
    }

    /// Check if a macro is defined.
    pub fn is_defined(&self, name: &str) -> bool {
        // Special case for __has_* operators - they are always "defined" for #ifdef purposes
        if name.starts_with("__has_") {
            return true;
        }
        self.macros.contains_key(name)
    }

    /// Get a macro definition.
    pub fn get(&self, name: &str) -> Option<&MacroDef> {
        self.macros.get(name)
    }

    /// Get a mutable reference to a macro definition.
    pub fn get_mut(&mut self, name: &str) -> Option<&mut MacroDef> {
        self.macros.get_mut(name)
    }

    /// Set the current line number for `__LINE__`.
    pub fn set_line(&self, line: usize) {
        self.line.set(line);
    }

    /// Get the current line number.
    pub fn get_line(&self) -> usize {
        self.line.get()
    }

    /// Increment and return the counter for `__COUNTER__`.
    pub fn next_counter(&self) -> usize {
        let val = self.counter.get();
        self.counter.set(val + 1);
        val
    }

    /// Update `__FILE__` macro in-place.
    pub fn set_file(&mut self, filename: &str) {
        let quoted = format!("\"{}\"", filename);
        if let Some(def) = self.macros.get_mut("__FILE__") {
            def.body = quoted;
        } else {
            self.define("__FILE__", &quoted);
        }
    }

    /// Iterate over all macros.
    pub fn iter(&self) -> impl Iterator<Item = (&String, &MacroDef)> {
        self.macros.iter()
    }

    /// Dump all macros in GCC -dM format.
    pub fn dump_defines(&self) -> String {
        let mut lines: Vec<String> = Vec::new();
        for (name, def) in &self.macros {
            // Skip special macros that shouldn't be dumped
            if name == "__LINE__" || name == "__COUNTER__" {
                continue;
            }

            if def.is_function_like {
                let params = if def.is_variadic {
                    if def.params.is_empty() {
                        "...".to_string()
                    } else {
                        let named: Vec<&str> = def
                            .params
                            .iter()
                            .take(def.params.len().saturating_sub(if def.has_named_variadic {
                                1
                            } else {
                                0
                            }))
                            .map(|s| s.as_str())
                            .collect();
                        if def.has_named_variadic {
                            format!("{}...", named.join(", "))
                        } else {
                            format!("{}, ...", named.join(", "))
                        }
                    }
                } else {
                    def.params.join(", ")
                };
                lines.push(format!("#define {}({}) {}", name, params, def.body));
            } else {
                lines.push(format!("#define {} {}", name, def.body));
            }
        }
        lines.sort();
        lines.join("\n")
    }
}

impl Default for MacroTable {
    fn default() -> Self {
        Self::new()
    }
}

// pf:ensures:macro_defs.expand_text.all_expanded all defined macros recursively expanded
// pf:ensures:macro_defs.expand_text.blue_paint_respected macros in expanding set not re-expanded
// pf:never:macro_defs.expand_text.never_infinite_recursion
/// Expand all macros in the given text.
///
/// The `expanding` set tracks macros currently being expanded to prevent infinite
/// recursion. Macros in this set are "blue-painted" - prefixed with a sentinel byte
/// that prevents recognition during rescanning.
pub fn expand_text(text: &str, macros: &MacroTable, expanding: &mut FxHashSet<String>) -> String {
    let bytes = text.as_bytes();
    let mut result = String::with_capacity(text.len() * 2);
    let mut i = 0;

    while i < bytes.len() {
        // Skip string literals
        if bytes[i] == b'"' {
            let start = i;
            i = skip_string_literal(bytes, i);
            result.push_str(&text[start..i]);
            continue;
        }

        // Skip character literals
        if bytes[i] == b'\'' {
            let start = i;
            i = skip_char_literal(bytes, i);
            result.push_str(&text[start..i]);
            continue;
        }

        // Check for blue-paint marker (already-expanded macro)
        if bytes[i] == BLUE_PAINT_MARKER {
            result.push(BLUE_PAINT_MARKER as char);
            i += 1;
            // Copy the following identifier as-is
            let start = i;
            while i < bytes.len() && is_ident_cont(bytes[i], macros.asm_mode) {
                i += 1;
            }
            result.push_str(&text[start..i]);
            continue;
        }

        // Check for paste protection markers
        if bytes[i] == PASTE_PROTECT_START || bytes[i] == PASTE_PROTECT_END {
            result.push(bytes[i] as char);
            i += 1;
            continue;
        }

        // Check for identifier start
        if is_ident_start(bytes[i]) {
            let ident_start = i;
            while i < bytes.len() && is_ident_cont(bytes[i], macros.asm_mode) {
                i += 1;
            }
            let ident = bytes_to_str(&bytes[ident_start..i]);

            // Try to expand the identifier as a macro
            let expanded = expand_identifier(ident, &text[i..], macros, expanding);
            match expanded {
                ExpandResult::Expanded(s, consumed) => {
                    result.push_str(&s);
                    i += consumed;
                }
                ExpandResult::BluePainted => {
                    // Macro is being recursively expanded - blue-paint it
                    result.push(BLUE_PAINT_MARKER as char);
                    result.push_str(ident);
                }
                ExpandResult::NotMacro => {
                    result.push_str(ident);
                }
            }
            continue;
        }

        // Regular character
        result.push(bytes[i] as char);
        i += 1;
    }

    result
}

/// Result of attempting to expand an identifier.
enum ExpandResult {
    /// Identifier was expanded to this string, consuming `usize` additional bytes
    Expanded(String, usize),
    /// Identifier is a macro currently being expanded (blue-paint it)
    BluePainted,
    /// Identifier is not a macro
    NotMacro,
}

/// Try to expand an identifier as a macro.
fn expand_identifier(
    ident: &str,
    rest: &str,
    macros: &MacroTable,
    expanding: &mut FxHashSet<String>,
) -> ExpandResult {
    // Check for special macros first
    match ident {
        "__LINE__" => {
            return ExpandResult::Expanded(macros.get_line().to_string(), 0);
        }
        "__COUNTER__" => {
            return ExpandResult::Expanded(macros.next_counter().to_string(), 0);
        }
        _ => {}
    }

    // Check if this macro is already being expanded
    if expanding.contains(ident) {
        return ExpandResult::BluePainted;
    }

    // Get the macro definition
    let mac = match macros.get(ident) {
        Some(m) => m,
        None => return ExpandResult::NotMacro,
    };

    if mac.is_function_like {
        // Function-like macro requires `(` after the name
        let rest_trimmed = rest.trim_start();
        if !rest_trimmed.starts_with('(') {
            return ExpandResult::NotMacro;
        }

        // Find where the ( starts in rest
        let paren_offset = rest.len() - rest_trimmed.len();

        // Parse arguments
        let (args, args_end) = parse_macro_args(rest_trimmed, macros.asm_mode);
        let total_consumed = paren_offset + args_end;

        // Check argument count
        let required_args = if mac.is_variadic {
            mac.params.len().saturating_sub(1)
        } else {
            mac.params.len()
        };

        // Handle empty argument lists
        let args = if args.len() == 1 && args[0].trim().is_empty() && mac.params.is_empty() {
            Vec::new()
        } else {
            args
        };

        if !mac.is_variadic && args.len() != mac.params.len() {
            // Wrong number of arguments - don't expand
            return ExpandResult::NotMacro;
        }

        if mac.is_variadic && args.len() < required_args {
            // Not enough arguments for variadic macro
            return ExpandResult::NotMacro;
        }

        // Expand the function-like macro
        let expanded = expand_function_macro(mac, &args, macros, expanding);
        ExpandResult::Expanded(expanded, total_consumed)
    } else {
        // Object-like macro
        expanding.insert(ident.to_string());
        let expanded = expand_text(&mac.body, macros, expanding);
        expanding.remove(ident);
        ExpandResult::Expanded(expanded, 0)
    }
}

// pf:requires:macro_defs.expand_function_macro.is_function_like
// pf:requires:macro_defs.expand_function_macro.arg_count matches or variadic
// pf:ensures:macro_defs.expand_function_macro.args_prescanned
// pf:ensures:macro_defs.expand_function_macro.stringify_correct
// pf:ensures:macro_defs.expand_function_macro.paste_correct
// pf:never:macro_defs.expand_function_macro.never_double_expand
/// Expand a function-like macro with the given arguments.
fn expand_function_macro(
    mac: &MacroDef,
    args: &[String],
    macros: &MacroTable,
    expanding: &mut FxHashSet<String>,
) -> String {
    // Build parameter-to-argument mapping
    let mut param_map: FxHashMap<&str, (String, String)> = FxHashMap::default();

    // First, map all named parameters
    for (i, param) in mac.params.iter().enumerate() {
        // For named variadic (e.g., `args...`), this is the last param and gets all remaining args
        if mac.has_named_variadic && i == mac.params.len() - 1 {
            let va_args: String = if i < args.len() {
                args[i..].join(", ")
            } else {
                String::new()
            };
            let raw = va_args.clone();
            let expanded = expand_text(&va_args, macros, expanding);
            param_map.insert(param.as_str(), (raw.clone(), expanded.clone()));
            param_map.insert("__VA_ARGS__", (raw, expanded));
        } else if i < args.len() {
            // Regular named parameter
            let raw = args[i].clone();
            let expanded = expand_text(&args[i], macros, expanding);
            param_map.insert(param.as_str(), (raw, expanded));
        }
    }

    // Handle anonymous variadic (...) - collect remaining args after all named params
    if mac.is_variadic && !mac.has_named_variadic {
        let va_start = mac.params.len();
        let va_args: String = if va_start < args.len() {
            args[va_start..].join(", ")
        } else {
            String::new()
        };
        let raw = va_args.clone();
        let expanded = expand_text(&va_args, macros, expanding);
        param_map.insert("__VA_ARGS__", (raw, expanded));
    }

    // Process stringification and token pasting
    let body = handle_stringify_and_paste(&mac.body, &param_map, macros.asm_mode);

    // Substitute parameters
    let substituted = substitute_params(&body, &param_map, macros.asm_mode);

    // Rescan with the macro name in the expanding set
    expanding.insert(mac.name.clone());
    let result = expand_text(&substituted, macros, expanding);
    expanding.remove(&mac.name);

    // NOTE: Anti-paste spaces are NOT inserted here. The C preprocessor
    // standard requires that token pasting via ## produces a single token,
    // and our paste-protect markers handle that. For tokens that would
    // accidentally paste during rescan, the markers are stripped at the
    // end of preprocessing, and the lexer handles tokenization correctly.
    result
}

// pf:requires:macro_defs.parse_macro_args.starts_after_paren
// pf:ensures:macro_defs.parse_macro_args.balanced
// pf:ensures:macro_defs.parse_macro_args.strings_skipped
// pf:never:macro_defs.parse_macro_args.never_unbalanced
/// Parse macro arguments starting from the opening `(`.
/// Returns the list of arguments and the number of bytes consumed (including parens).
pub fn parse_macro_args(text: &str, _asm_mode: bool) -> (Vec<String>, usize) {
    let bytes = text.as_bytes();
    if bytes.is_empty() || bytes[0] != b'(' {
        return (Vec::new(), 0);
    }

    let mut args = Vec::new();
    let mut current_arg = String::new();
    let mut depth = 0;
    let mut i = 0;

    while i < bytes.len() {
        let b = bytes[i];

        // Track parenthesis depth
        if b == b'(' {
            depth += 1;
            if depth == 1 {
                // Skip the opening paren
                i += 1;
                continue;
            }
        }

        if b == b')' {
            depth -= 1;
            if depth == 0 {
                // End of arguments
                args.push(current_arg.trim().to_string());
                return (args, i + 1);
            }
        }

        // Skip string literals
        if b == b'"' {
            let start = i;
            i = skip_string_literal(bytes, i);
            current_arg.push_str(&text[start..i]);
            continue;
        }

        // Skip character literals
        if b == b'\'' {
            let start = i;
            i = skip_char_literal(bytes, i);
            current_arg.push_str(&text[start..i]);
            continue;
        }

        // Comma separates arguments at depth 1
        if b == b',' && depth == 1 {
            args.push(current_arg.trim().to_string());
            current_arg = String::new();
            i += 1;
            continue;
        }

        current_arg.push(b as char);
        i += 1;
    }

    // Unterminated argument list
    args.push(current_arg.trim().to_string());
    (args, bytes.len())
}

// pf:ensures:macro_defs.handle_stringify_and_paste.cow_borrowed when no # characters
// pf:never:macro_defs.handle_stringify_and_paste.never_misparse_string
/// Process stringification (`#`) and token pasting (`##`) in a macro body.
fn handle_stringify_and_paste(
    body: &str,
    param_map: &FxHashMap<&str, (String, String)>,
    asm_mode: bool,
) -> String {
    // Fast path: no special operators
    if !body.contains('#') {
        return body.to_string();
    }

    let bytes = body.as_bytes();
    let mut result = String::with_capacity(body.len());
    let mut i = 0;

    while i < bytes.len() {
        // Skip string literals
        if bytes[i] == b'"' {
            let start = i;
            i = skip_string_literal(bytes, i);
            result.push_str(&body[start..i]);
            continue;
        }

        // Skip character literals
        if bytes[i] == b'\'' {
            let start = i;
            i = skip_char_literal(bytes, i);
            result.push_str(&body[start..i]);
            continue;
        }

        // Check for ## (token pasting)
        if i + 1 < bytes.len() && bytes[i] == b'#' && bytes[i + 1] == b'#' {
            // Remove trailing whitespace from result
            while result.ends_with(' ') || result.ends_with('\t') {
                result.pop();
            }

            // Find and wrap the preceding token in paste-protect markers
            // We need to identify the last token in result and wrap it
            let result_bytes = result.as_bytes();
            let left_token_start = if result.is_empty() {
                result.len()
            } else {
                // Scan backward to find the start of the last token
                let mut j = result_bytes.len();
                let mut already_protected = false;
                while j > 0 {
                    let c = result_bytes[j - 1];
                    if c == PASTE_PROTECT_END {
                        // Already paste-protected, leave it alone
                        already_protected = true;
                        break;
                    }
                    if is_ident_cont(c, asm_mode) || c == PASTE_PROTECT_START {
                        j -= 1;
                    } else {
                        break;
                    }
                }
                if already_protected {
                    result.len()
                } else {
                    j
                }
            };

            // Extract the left token and wrap it
            if left_token_start < result.len() {
                let left_token: String = result[left_token_start..].to_string();
                result.truncate(left_token_start);
                // Check if it's a parameter and use raw value
                if let Some((raw, _)) = param_map.get(left_token.as_str()) {
                    result.push(PASTE_PROTECT_START as char);
                    result.push_str(raw);
                    result.push(PASTE_PROTECT_END as char);
                } else {
                    result.push(PASTE_PROTECT_START as char);
                    result.push_str(&left_token);
                    result.push(PASTE_PROTECT_END as char);
                }
            }

            i += 2;

            // Skip leading whitespace after ##
            while i < bytes.len() && (bytes[i] == b' ' || bytes[i] == b'\t') {
                i += 1;
            }

            // Handle GNU extension: , ## __VA_ARGS__ when __VA_ARGS__ is empty
            // removes the comma
            if i < bytes.len() && is_ident_start(bytes[i]) {
                let ident_start = i;
                while i < bytes.len() && is_ident_cont(bytes[i], asm_mode) {
                    i += 1;
                }
                let ident = bytes_to_str(&bytes[ident_start..i]);

                if ident == "__VA_ARGS__" {
                    if let Some((raw, _)) = param_map.get("__VA_ARGS__") {
                        if raw.is_empty() {
                            // Remove preceding comma
                            while result.ends_with(',') || result.ends_with(' ') {
                                result.pop();
                            }
                            continue;
                        } else {
                            // Paste with the raw value
                            result.push(PASTE_PROTECT_START as char);
                            result.push_str(raw);
                            result.push(PASTE_PROTECT_END as char);
                            continue;
                        }
                    }
                } else if let Some((raw, _)) = param_map.get(ident) {
                    // Paste with the raw argument value
                    result.push(PASTE_PROTECT_START as char);
                    result.push_str(raw);
                    result.push(PASTE_PROTECT_END as char);
                    continue;
                } else {
                    // Not a parameter, paste literally
                    result.push(PASTE_PROTECT_START as char);
                    result.push_str(ident);
                    result.push(PASTE_PROTECT_END as char);
                    continue;
                }
            }

            continue;
        }

        // Check for # (stringification)
        if bytes[i] == b'#' {
            i += 1;

            // Skip whitespace after #
            while i < bytes.len() && (bytes[i] == b' ' || bytes[i] == b'\t') {
                i += 1;
            }

            // Get the parameter name
            if i < bytes.len() && is_ident_start(bytes[i]) {
                let ident_start = i;
                while i < bytes.len() && is_ident_cont(bytes[i], asm_mode) {
                    i += 1;
                }
                let ident = bytes_to_str(&bytes[ident_start..i]);

                if let Some((raw, _)) = param_map.get(ident) {
                    // Stringify the raw argument
                    let escaped = stringify_escape(raw.trim());
                    result.push('"');
                    result.push_str(&escaped);
                    result.push('"');
                    continue;
                } else if ident == "__VA_ARGS__" {
                    if let Some((raw, _)) = param_map.get("__VA_ARGS__") {
                        let escaped = stringify_escape(raw.trim());
                        result.push('"');
                        result.push_str(&escaped);
                        result.push('"');
                        continue;
                    }
                }

                // Not a parameter - keep the # and identifier
                result.push('#');
                result.push_str(ident);
                continue;
            }

            // Lone # - keep it
            result.push('#');
            continue;
        }

        result.push(bytes[i] as char);
        i += 1;
    }

    result
}

/// Substitute parameters in a macro body with their expanded values.
fn substitute_params(
    body: &str,
    param_map: &FxHashMap<&str, (String, String)>,
    asm_mode: bool,
) -> String {
    let bytes = body.as_bytes();
    let mut result = String::with_capacity(body.len());
    let mut i = 0;

    while i < bytes.len() {
        // Skip string literals
        if bytes[i] == b'"' {
            let start = i;
            i = skip_string_literal(bytes, i);
            result.push_str(&body[start..i]);
            continue;
        }

        // Skip character literals
        if bytes[i] == b'\'' {
            let start = i;
            i = skip_char_literal(bytes, i);
            result.push_str(&body[start..i]);
            continue;
        }

        // Skip paste-protected regions
        if bytes[i] == PASTE_PROTECT_START {
            result.push(bytes[i] as char);
            i += 1;
            while i < bytes.len() && bytes[i] != PASTE_PROTECT_END {
                result.push(bytes[i] as char);
                i += 1;
            }
            if i < bytes.len() {
                result.push(bytes[i] as char);
                i += 1;
            }
            continue;
        }

        // Check for identifier
        if is_ident_start(bytes[i]) {
            let ident_start = i;
            while i < bytes.len() && is_ident_cont(bytes[i], asm_mode) {
                i += 1;
            }
            let ident = bytes_to_str(&bytes[ident_start..i]);

            // Check if it's a parameter
            if let Some((_, expanded)) = param_map.get(ident) {
                result.push_str(expanded);
            } else {
                result.push_str(ident);
            }
            continue;
        }

        result.push(bytes[i] as char);
        i += 1;
    }

    result
}

/// Insert anti-paste spaces between tokens that would otherwise paste together.
fn insert_anti_paste_spaces(text: &str) -> String {
    if text.is_empty() {
        return String::new();
    }

    let bytes = text.as_bytes();
    let mut result = String::with_capacity(text.len() + text.len() / 10);
    let mut i = 0;

    while i < bytes.len() {
        let c = bytes[i] as char;
        result.push(c);

        // Skip over paste-protected regions without inserting anti-paste spaces
        if bytes[i] == PASTE_PROTECT_START {
            i += 1;
            while i < bytes.len() && bytes[i] != PASTE_PROTECT_END {
                result.push(bytes[i] as char);
                i += 1;
            }
            if i < bytes.len() {
                result.push(bytes[i] as char);
                i += 1;
            }
            continue;
        }

        // Skip over string literals without inserting anti-paste spaces
        if bytes[i] == b'"' {
            i += 1;
            while i < bytes.len() {
                result.push(bytes[i] as char);
                if bytes[i] == b'"' {
                    i += 1;
                    break;
                }
                if bytes[i] == b'\\' && i + 1 < bytes.len() {
                    i += 1;
                    result.push(bytes[i] as char);
                }
                i += 1;
            }
            continue;
        }

        // Skip over character literals without inserting anti-paste spaces
        if bytes[i] == b'\'' {
            i += 1;
            while i < bytes.len() {
                result.push(bytes[i] as char);
                if bytes[i] == b'\'' {
                    i += 1;
                    break;
                }
                if bytes[i] == b'\\' && i + 1 < bytes.len() {
                    i += 1;
                    result.push(bytes[i] as char);
                }
                i += 1;
            }
            continue;
        }

        // Check if we need to insert anti-paste space
        // But don't insert space before a paste-protect marker
        if i + 1 < bytes.len() {
            let next = bytes[i + 1];
            if next != PASTE_PROTECT_START && next != PASTE_PROTECT_END {
                if would_paste_tokens(c, next as char) {
                    result.push(' ');
                }
            }
        }

        i += 1;
    }

    result
}

/// Parse a #define directive and return the macro definition.
pub fn parse_define(args: &str, asm_mode: bool) -> Option<MacroDef> {
    let args = args.trim();
    if args.is_empty() {
        return None;
    }

    let bytes = args.as_bytes();

    // Get macro name
    if !is_ident_start(bytes[0]) {
        return None;
    }

    let mut i = 0;
    while i < bytes.len() && is_ident_cont(bytes[i], asm_mode) {
        i += 1;
    }
    let name = bytes_to_str(&bytes[..i]).to_string();

    // Check for function-like macro (immediate `(` after name)
    if i < bytes.len() && bytes[i] == b'(' {
        i += 1;

        // Parse parameters
        let mut params = Vec::new();
        let mut is_variadic = false;
        let mut has_named_variadic = false;

        // Skip whitespace
        while i < bytes.len() && (bytes[i] == b' ' || bytes[i] == b'\t') {
            i += 1;
        }

        // Check for empty parameter list
        if i < bytes.len() && bytes[i] == b')' {
            i += 1;
        } else {
            // Parse parameter names
            loop {
                // Skip whitespace
                while i < bytes.len() && (bytes[i] == b' ' || bytes[i] == b'\t') {
                    i += 1;
                }

                // Check for ...
                if i + 2 < bytes.len()
                    && bytes[i] == b'.'
                    && bytes[i + 1] == b'.'
                    && bytes[i + 2] == b'.'
                {
                    is_variadic = true;
                    i += 3;

                    // Skip whitespace and find closing paren
                    while i < bytes.len() && bytes[i] != b')' {
                        i += 1;
                    }
                    if i < bytes.len() {
                        i += 1;
                    }
                    break;
                }

                // Get parameter name
                if i < bytes.len() && is_ident_start(bytes[i]) {
                    let param_start = i;
                    while i < bytes.len() && is_ident_cont(bytes[i], asm_mode) {
                        i += 1;
                    }
                    let param = bytes_to_str(&bytes[param_start..i]).to_string();

                    // Check for GNU named variadic: `args...`
                    while i < bytes.len() && (bytes[i] == b' ' || bytes[i] == b'\t') {
                        i += 1;
                    }
                    if i + 2 < bytes.len()
                        && bytes[i] == b'.'
                        && bytes[i + 1] == b'.'
                        && bytes[i + 2] == b'.'
                    {
                        is_variadic = true;
                        has_named_variadic = true;
                        params.push(param);
                        i += 3;

                        // Find closing paren
                        while i < bytes.len() && bytes[i] != b')' {
                            i += 1;
                        }
                        if i < bytes.len() {
                            i += 1;
                        }
                        break;
                    }

                    params.push(param);
                }

                // Skip whitespace
                while i < bytes.len() && (bytes[i] == b' ' || bytes[i] == b'\t') {
                    i += 1;
                }

                // Check for comma or closing paren
                if i < bytes.len() && bytes[i] == b',' {
                    i += 1;
                    continue;
                } else if i < bytes.len() && bytes[i] == b')' {
                    i += 1;
                    break;
                } else {
                    break;
                }
            }
        }

        // Skip whitespace before body
        while i < bytes.len() && (bytes[i] == b' ' || bytes[i] == b'\t') {
            i += 1;
        }

        let body = if i < bytes.len() {
            bytes_to_str(&bytes[i..]).to_string()
        } else {
            String::new()
        };

        Some(MacroDef {
            name,
            is_function_like: true,
            params,
            is_variadic,
            has_named_variadic,
            body,
        })
    } else {
        // Object-like macro
        // Skip whitespace before body
        while i < bytes.len() && (bytes[i] == b' ' || bytes[i] == b'\t') {
            i += 1;
        }

        let body = if i < bytes.len() {
            bytes_to_str(&bytes[i..]).to_string()
        } else {
            String::new()
        };

        Some(MacroDef::object(&name, &body))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_object_macro_expansion() {
        let mut macros = MacroTable::new();
        macros.define("X", "42");

        let mut expanding = FxHashSet::default();
        let result = expand_text("int a = X;", &macros, &mut expanding);
        assert_eq!(result, "int a = 42;");
    }

    #[test]
    fn test_function_macro_expansion() {
        let mut macros = MacroTable::new();
        macros.define_function(
            "F",
            vec!["a".to_string(), "b".to_string()],
            "(a) + (b)",
            false,
        );

        let mut expanding = FxHashSet::default();
        let result = expand_text("F(1, 2)", &macros, &mut expanding);
        assert_eq!(result, "(1) + (2)");
    }

    #[test]
    fn test_recursive_macro_prevention() {
        let mut macros = MacroTable::new();
        macros.define("A", "A");

        let mut expanding = FxHashSet::default();
        let result = expand_text("A", &macros, &mut expanding);
        // Should contain blue-paint marker
        assert!(result.contains(BLUE_PAINT_MARKER as char));
    }

    #[test]
    fn test_parse_macro_args() {
        let (args, _) = parse_macro_args("(a, b, c)", false);
        assert_eq!(args, vec!["a", "b", "c"]);

        let (args, _) = parse_macro_args("(a(1,2), b)", false);
        assert_eq!(args, vec!["a(1,2)", "b"]);

        let (args, _) = parse_macro_args("(\",\", b)", false);
        assert_eq!(args, vec!["\",\"", "b"]);
    }

    #[test]
    fn test_parse_define() {
        let def = parse_define("X 42", false).unwrap();
        assert_eq!(def.name, "X");
        assert!(!def.is_function_like);
        assert_eq!(def.body, "42");

        let def = parse_define("F(a, b) a + b", false).unwrap();
        assert_eq!(def.name, "F");
        assert!(def.is_function_like);
        assert_eq!(def.params, vec!["a", "b"]);
        assert_eq!(def.body, "a + b");

        let def = parse_define("V(...) __VA_ARGS__", false).unwrap();
        assert!(def.is_variadic);
    }

    #[test]
    fn test_stringify() {
        let mut macros = MacroTable::new();
        macros.define_function("S", vec!["x".to_string()], "#x", false);

        let mut expanding = FxHashSet::default();
        let result = expand_text("S(hello)", &macros, &mut expanding);
        assert_eq!(result, "\"hello\"");
    }
}
