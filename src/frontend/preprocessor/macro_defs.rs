//! Macro definitions and expansion: MacroDef, MacroTable, expand_text, stringify, paste.

use std::borrow::Cow;
use std::cell::Cell;

use crate::common::fx_hash::{FxHashMap, FxHashSet};
use crate::frontend::preprocessor::utils::{is_ident_cont, is_ident_start, skip_char_literal, skip_string_literal, bytes_to_str};

/// Internal marker: blue-paint prefix for currently-expanding macro names (prevents recursion).
pub const BLUE_PAINT: u8 = 0x01;
/// Paste-protection start (wraps ## result so it isn't re-substituted in same pass).
pub const PASTE_START: u8 = 0x02;
/// Paste-protection end.
pub const PASTE_END: u8 = 0x03;

/// Single macro definition.
#[derive(Debug, Clone)]
pub struct MacroDef {
    pub name: String,
    pub is_function_like: bool,
    pub params: Vec<String>,
    pub is_variadic: bool,
    pub has_named_variadic: bool,
    pub body: String,
}

/// Table of macros plus asm_mode and special state for __LINE__, __COUNTER__.
/// __FILE__ and __BASE_FILE__ are stored as normal macro entries (body updated by set_file/set_base_file).
pub struct MacroTable {
    pub macros: FxHashMap<String, MacroDef>,
    pub asm_mode: bool,
    pub line: Cell<usize>,
    pub counter: Cell<usize>,
}

impl MacroTable {
    pub fn new(asm_mode: bool) -> Self {
        MacroTable {
            macros: FxHashMap::default(),
            asm_mode,
            line: Cell::new(1),
            counter: Cell::new(0),
        }
    }

    pub fn set_line(&self, n: usize) {
        self.line.set(n);
    }

    pub fn set_file(&mut self, s: &str) {
        let body = format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""));
        self.macros
            .entry("__FILE__".to_string())
            .and_modify(|m| m.body = body.clone())
            .or_insert_with(|| MacroDef {
                name: "__FILE__".to_string(),
                is_function_like: false,
                params: vec![],
                is_variadic: false,
                has_named_variadic: false,
                body,
            });
    }

    pub fn set_base_file(&mut self, s: &str) {
        let body = format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""));
        self.macros
            .entry("__BASE_FILE__".to_string())
            .and_modify(|m| m.body = body.clone())
            .or_insert_with(|| MacroDef {
                name: "__BASE_FILE__".to_string(),
                is_function_like: false,
                params: vec![],
                is_variadic: false,
                has_named_variadic: false,
                body,
            });
    }

    pub fn get(&self, name: &str) -> Option<&MacroDef> {
        self.macros.get(name)
    }

    pub fn insert(&mut self, name: String, def: MacroDef) {
        self.macros.insert(name, def);
    }

    pub fn remove(&mut self, name: &str) -> Option<MacroDef> {
        self.macros.remove(name)
    }

    pub fn is_defined(&self, name: &str) -> bool {
        if name == "__LINE__" || name == "__COUNTER__" {
            return true;
        }
        self.macros.contains_key(name)
    }
}

/// Returns true if adjacent chars would form a multi-char operator or comment (++, --, //, <<, >>, etc.).
pub fn would_paste_tokens(left: char, right: char) -> bool {
    let (a, b) = (left as u8, right as u8);
    matches!(
        (a, b),
        (b'+', b'+')
            | (b'-', b'-')
            | (b'/', b'/')
            | (b'<', b'<')
            | (b'>', b'>')
            | (b'&', b'&')
            | (b'|', b'|')
            | (b'.', b'.')
            | (b'*', b'*')
            | (b'=', b'=')
            | (b'!', b'=')
            | (b'#', b'#')
    )
}

/// Parse macro arguments: text after '(', return (args, position after ')').
/// Commas and parens inside string/char literals are skipped.
pub fn parse_macro_args(text: &str, start: usize) -> (Vec<&str>, usize) {
    let bytes = text.as_bytes();
    if start >= bytes.len() || bytes[start] != b'(' {
        return (vec![], start);
    }
    let mut i = start + 1;
    let mut args = Vec::new();
    let mut depth = 1i32;
    let mut arg_start = i;

    while i < bytes.len() && depth > 0 {
        let b = bytes[i];
        if b == b'"' {
            i = skip_string_literal(bytes, i);
            continue;
        }
        if b == b'\'' {
            i = skip_char_literal(bytes, i);
            continue;
        }
        if b == b'(' {
            depth += 1;
            i += 1;
            continue;
        }
        if b == b')' {
            depth -= 1;
            if depth == 0 {
                let arg = trim_arg(bytes_to_str(&bytes[arg_start..i]));
                if !arg.is_empty() || !args.is_empty() {
                    args.push(arg);
                }
                return (args, i + 1);
            }
            i += 1;
            continue;
        }
        if b == b',' && depth == 1 {
            let arg = trim_arg(bytes_to_str(&bytes[arg_start..i]));
            args.push(arg);
            i += 1;
            arg_start = i;
            continue;
        }
        i += 1;
    }
    (args, i)
}

fn trim_arg(s: &str) -> &str {
    s.trim()
}

/// Stringify one argument: wrap in quotes, escape " and \.
fn stringify_arg(raw: &str) -> String {
    let mut out = String::from("\"");
    for c in raw.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            _ => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Process # and ## in body. Uses raw args for # and ##. Returns Cow::Borrowed(body) when no #.
pub fn handle_stringify_and_paste<'a>(
    body: &'a str,
    args_raw: &[&str],
    params: &[String],
    variadic_name: Option<&str>,
) -> Cow<'a, str> {
    if !body.contains('#') {
        return Cow::Borrowed(body);
    }
    let bytes = body.as_bytes();
    let mut out = String::with_capacity(body.len());
    let mut i = 0;

    while i < bytes.len() {
        if bytes[i] == b'"' {
            let start = i;
            i = skip_string_literal(bytes, i);
            out.push_str(bytes_to_str(&bytes[start..i]));
            continue;
        }
        if bytes[i] == b'\'' {
            let start = i;
            i = skip_char_literal(bytes, i);
            out.push_str(bytes_to_str(&bytes[start..i]));
            continue;
        }
        if bytes[i] == b'#' && i + 1 < bytes.len() {
            if bytes[i + 1] == b'#' {
                i += 2;
                let left_end = out.len();
                trim_trailing_whitespace(&mut out);
                let left_start = out.len();
                skip_whitespace(bytes, &mut i);
                let (right, new_i) = read_paste_operand(bytes, i, params, variadic_name, args_raw);
                i = new_i;
                let need_space_left = left_start < left_end
                    && out.as_bytes().last().map(|&b| would_paste_tokens(b as char, right.chars().next().unwrap_or(' '))).unwrap_or(false);
                let need_space_right = right.chars().next().map(|c| {
                    out.as_bytes().last().map(|&b| would_paste_tokens(b as char, c)) == Some(true)
                }).unwrap_or(false);
                if need_space_left || need_space_right {
                    out.push(' ');
                }
                out.push(PASTE_START as char);
                out.push_str(&right);
                out.push(PASTE_END as char);
                continue;
            }
            i += 1;
            skip_whitespace(bytes, &mut i);
            let name_start = i;
            while i < bytes.len() && (is_ident_start(bytes[i]) || (i > name_start && is_ident_cont(bytes[i], false))) {
                i += 1;
            }
            let name = bytes_to_str(&bytes[name_start..i]);
            let idx = params.iter().position(|p| p == name);
            let arg = if let Some(idx) = idx {
                args_raw.get(idx).copied().unwrap_or("")
            } else if variadic_name == Some(name) {
                args_raw.get(params.len()).copied().unwrap_or("")
            } else {
                ""
            };
            out.push_str(&stringify_arg(arg));
            continue;
        }
        out.push(bytes[i] as char);
        i += 1;
    }
    Cow::Owned(out)
}

fn trim_trailing_whitespace(s: &mut String) {
    while s.ends_with(' ') || s.ends_with('\t') {
        s.pop();
    }
}

fn skip_whitespace(bytes: &[u8], i: &mut usize) {
    while *i < bytes.len() && (bytes[*i] == b' ' || bytes[*i] == b'\t') {
        *i += 1;
    }
}

fn read_paste_operand(
    bytes: &[u8],
    mut i: usize,
    params: &[String],
    variadic_name: Option<&str>,
    args_raw: &[&str],
) -> (String, usize) {
    skip_whitespace(bytes, &mut i);
    if i >= bytes.len() {
        return (String::new(), i);
    }
    if is_ident_start(bytes[i]) {
        let start = i;
        while i < bytes.len() && (is_ident_start(bytes[i]) || (i > start && is_ident_cont(bytes[i], false))) {
            i += 1;
        }
        let name = bytes_to_str(&bytes[start..i]);
        let idx = params.iter().position(|p| p == name);
        let arg = if let Some(idx) = idx {
            args_raw.get(idx).copied().unwrap_or("").trim().to_string()
        } else if variadic_name == Some(name) {
            args_raw.get(params.len()).copied().unwrap_or("").trim().to_string()
        } else {
            name.to_string()
        };
        return (arg, i);
    }
    let start = i;
    while i < bytes.len() && !bytes[i].is_ascii_whitespace() && bytes[i] != b'#' {
        i += 1;
    }
    (bytes_to_str(&bytes[start..i]).to_string(), i)
}

/// Substitute parameters in body with expanded args. Expands __VA_ARGS__ / named variadic.
/// Paste-protection markers (PASTE_START/END) are stripped here so pasted text is visible for rescan.
pub fn substitute_params(
    body: &str,
    params: &[String],
    expanded_args: &[String],
    variadic_name: Option<&str>,
) -> String {
    let mut out = String::with_capacity(body.len());
    let bytes = body.as_bytes();
    let mut i = 0;

    while i < bytes.len() {
        if bytes[i] == PASTE_START {
            i += 1;
            let mut inner = String::new();
            while i < bytes.len() && bytes[i] != PASTE_END {
                inner.push(bytes[i] as char);
                i += 1;
            }
            if i < bytes.len() {
                i += 1;
            }
            out.push_str(inner.trim());
            continue;
        }
        if bytes[i] == b'"' {
            let start = i;
            i = skip_string_literal(bytes, i);
            out.push_str(bytes_to_str(&bytes[start..i]));
            continue;
        }
        if bytes[i] == b'\'' {
            let start = i;
            i = skip_char_literal(bytes, i);
            out.push_str(bytes_to_str(&bytes[start..i]));
            continue;
        }
        if is_ident_start(bytes[i]) {
            let start = i;
            while i < bytes.len() && (is_ident_start(bytes[i]) || (i > start && is_ident_cont(bytes[i], false))) {
                i += 1;
            }
            let name = bytes_to_str(&bytes[start..i]);
            let replacement = if name == "__VA_ARGS__" || variadic_name == Some(name) {
                expanded_args.get(params.len()).cloned().unwrap_or_default()
            } else if let Some(idx) = params.iter().position(|p| p == name) {
                expanded_args.get(idx).cloned().unwrap_or_default()
            } else {
                out.push_str(name);
                i = start;
                i += name.len();
                continue;
            };
            out.push_str(&replacement);
            continue;
        }
        out.push(bytes[i] as char);
        i += 1;
    }
    out
}

/// Expand all macros in text. Blue-paints names in `expanding` set.
pub fn expand_text(
    text: &str,
    table: &MacroTable,
    expanding: &mut FxHashSet<String>,
) -> String {
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;

    while i < bytes.len() {
        if bytes[i] == BLUE_PAINT {
            i += 1;
            let start = i;
            while i < bytes.len() && (is_ident_start(bytes[i]) || (i > start && is_ident_cont(bytes[i], table.asm_mode))) {
                i += 1;
            }
            out.push_str(bytes_to_str(&bytes[start..i]));
            continue;
        }
        if bytes[i] == b'"' {
            let start = i;
            i = skip_string_literal(bytes, i);
            out.push_str(bytes_to_str(&bytes[start..i]));
            continue;
        }
        if bytes[i] == b'\'' {
            let start = i;
            i = skip_char_literal(bytes, i);
            out.push_str(bytes_to_str(&bytes[start..i]));
            continue;
        }
        if is_ident_start(bytes[i]) {
            let start = i;
            while i < bytes.len() && (is_ident_start(bytes[i]) || (i > start && is_ident_cont(bytes[i], table.asm_mode))) {
                i += 1;
            }
            let name = bytes_to_str(&bytes[start..i]);
            let mut j = i;
            while j < bytes.len() && (bytes[j] == b' ' || bytes[j] == b'\t') {
                j += 1;
            }
            let mac = table.get(name);
            let expanded = if let Some(mac) = mac {
                if mac.is_function_like && j < bytes.len() && bytes[j] == b'(' {
                    let (args_raw, end) = parse_macro_args(text, j);
                    i = end;
                    let n_required = if mac.is_variadic {
                        mac.params.len().saturating_sub(1)
                    } else {
                        mac.params.len()
                    };
                    if args_raw.len() < n_required {
                        name.to_string()
                    } else {
                        let expanded_args = build_expanded_args(mac, &args_raw, table, expanding);
                        expand_function_macro(mac, args_raw, expanded_args, table, expanding)
                    }
                } else {
                    expand_identifier(name, table, expanding)
                }
            } else {
                expand_identifier(name, table, expanding)
            };
            out.push_str(&expanded);
            continue;
        }
        out.push(bytes[i] as char);
        i += 1;
    }
    out
}

/// Expand a single identifier (macro name or __LINE__/__COUNTER__/__FILE__/__BASE_FILE__).
fn expand_identifier(
    name: &str,
    table: &MacroTable,
    expanding: &mut FxHashSet<String>,
) -> String {
    if name == "__LINE__" {
        return table.line.get().to_string();
    }
    if name == "__COUNTER__" {
        let n = table.counter.get();
        table.counter.set(n + 1);
        return n.to_string();
    }
    if name == "__FILE__" {
        return table
            .macros
            .get("__FILE__")
            .map(|m| m.body.clone())
            .unwrap_or_else(|| "\"<unknown>\"".to_string());
    }
    if name == "__BASE_FILE__" {
        return table
            .macros
            .get("__BASE_FILE__")
            .map(|m| m.body.clone())
            .unwrap_or_else(|| "\"<unknown>\"".to_string());
    }
    if expanding.contains(name) {
        return format!("{}{}", BLUE_PAINT as char, name);
    }
    let mac = match table.get(name) {
        Some(m) => m,
        None => return name.to_string(),
    };
    if !mac.is_function_like {
        expanding.insert(name.to_string());
        let result = expand_text(&mac.body, table, expanding);
        expanding.remove(name);
        return result;
    }
    name.to_string()
}

fn param_used_with_stringify_or_paste(body: &str, param: &str) -> bool {
    let body = body.as_bytes();
    let param_b = param.as_bytes();
    let mut i = 0;
    while i < body.len() {
        if body[i] == b'"' {
            i = skip_string_literal(body, i);
            continue;
        }
        if body[i] == b'\'' {
            i = skip_char_literal(body, i);
            continue;
        }
        if body[i] == b'#' && i + 1 < body.len() {
            if body[i + 1] == b'#' {
                i += 2;
                continue;
            }
            let after = i + 1;
            let mut j = after;
            while j < body.len() && (body[j] == b' ' || body[j] == b'\t') {
                j += 1;
            }
            if j + param_b.len() <= body.len() && &body[j..j + param_b.len()] == param_b {
                return true;
            }
            i = j;
            continue;
        }
        if i + param_b.len() <= body.len() && &body[i..i + param_b.len()] == param_b {
            let before = i.wrapping_sub(1);
            let after = i + param_b.len();
            let before_hash = before < body.len() && body[before] == b'#';
            let after_hash = after + 1 <= body.len() && body[after] == b'#' && body[after + 1] == b'#';
            let after_space_then_hash = after < body.len();
            let after_space_then_hash = after_space_then_hash && {
                let mut k = after;
                while k < body.len() && (body[k] == b' ' || body[k] == b'\t') {
                    k += 1;
                }
                k + 1 <= body.len() && body[k] == b'#'
            };
            if before_hash || after_hash || after_space_then_hash {
                return true;
            }
        }
        i += 1;
    }
    false
}

fn build_expanded_args(
    mac: &MacroDef,
    args_raw: &[&str],
    table: &MacroTable,
    expanding: &mut FxHashSet<String>,
) -> Vec<String> {
    let n = mac.params.len();
    let use_raw: Vec<bool> = mac
        .params
        .iter()
        .map(|p| param_used_with_stringify_or_paste(&mac.body, p))
        .collect();
    let fixed = if mac.is_variadic { n.saturating_sub(1) } else { n };
    let mut out = Vec::with_capacity(n);
    for i in 0..fixed {
        let arg = args_raw.get(i).copied().unwrap_or("");
        let use_raw_i = use_raw.get(i).copied().unwrap_or(false);
        out.push(if use_raw_i {
            arg.trim().to_string()
        } else {
            expand_text(arg, table, expanding)
        });
    }
    if mac.is_variadic {
        let variadic_raw = if args_raw.len() > fixed {
            args_raw[fixed..].join(", ")
        } else {
            String::new()
        };
        let use_raw_var = use_raw.get(fixed).copied().unwrap_or(false);
        out.push(if use_raw_var {
            variadic_raw.trim().to_string()
        } else {
            expand_text(&variadic_raw, table, expanding)
        });
    }
    while out.len() < n {
        out.push(String::new());
    }
    out
}

/// Expand a function-like macro invocation: body already has #/## applied; we substitute and rescan.
pub fn expand_function_macro(
    mac: &MacroDef,
    args_raw: Vec<&str>,
    expanded_args: Vec<String>,
    table: &MacroTable,
    expanding: &mut FxHashSet<String>,
) -> String {
    let variadic_name = if mac.has_named_variadic {
        mac.params.last().map(String::as_str)
    } else {
        None
    };
    let body_after_paste = handle_stringify_and_paste(
        &mac.body,
        &args_raw,
        &mac.params,
        variadic_name,
    );
    let substituted = substitute_params(
        body_after_paste.as_ref(),
        &mac.params,
        &expanded_args,
        variadic_name,
    );
    expanding.insert(mac.name.clone());
    let mut result = expand_text(&substituted, table, expanding);
    expanding.remove(&mac.name);
    result = insert_anti_paste_spaces(&result);
    result
}

fn insert_anti_paste_spaces(s: &str) -> String {
    let bytes = s.as_bytes();
    if bytes.len() < 2 {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len() + 16);
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'"' {
            let start = i;
            i = skip_string_literal(bytes, i);
            out.push_str(bytes_to_str(&bytes[start..i]));
            continue;
        }
        if bytes[i] == b'\'' {
            let start = i;
            i = skip_char_literal(bytes, i);
            out.push_str(bytes_to_str(&bytes[start..i]));
            continue;
        }
        let need_space = i > 0
            && i < bytes.len()
            && would_paste_tokens(bytes[i - 1] as char, bytes[i] as char);
        if need_space {
            out.push(' ');
        }
        out.push(bytes[i] as char);
        i += 1;
    }
    out
}

/// Strip internal markers (blue-paint, paste) from final output.
pub fn strip_markers(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == BLUE_PAINT || bytes[i] == PASTE_START || bytes[i] == PASTE_END {
            i += 1;
            continue;
        }
        out.push(bytes[i] as char);
        i += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn would_paste_detects_operators() {
        assert!(would_paste_tokens('/', '/'));
        assert!(would_paste_tokens('+', '+'));
        assert!(would_paste_tokens('<', '<'));
        assert!(!would_paste_tokens('a', 'b'));
    }

    #[test]
    fn parse_macro_args_balanced() {
        let (args, pos) = parse_macro_args("(a(b),c)", 0);
        assert_eq!(args.len(), 2);
        assert_eq!(args[0], "a(b)");
        assert_eq!(args[1], "c");
        assert_eq!(pos, 8);
    }
}
