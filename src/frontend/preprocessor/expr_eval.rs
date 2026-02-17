//! Expression preprocessing for #if: resolve defined(), __has_builtin(), __has_include(), etc.

use crate::frontend::preprocessor::macro_defs::MacroTable;
use crate::frontend::preprocessor::utils::{bytes_to_str, is_ident_cont, is_ident_start, skip_char_literal, skip_string_literal};

/// Replace defined(X), defined X, __has_builtin(X), __has_attribute(X), __has_include(X), etc.
/// with 1 or 0. Does NOT macro-expand the argument to defined().
pub fn resolve_defined_in_expr(expr: &str, macro_table: &MacroTable) -> String {
    let bytes = expr.as_bytes();
    let mut out = String::with_capacity(expr.len());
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
        if is_ident_start(bytes[i]) {
            let start = i;
            while i < bytes.len() && (is_ident_start(bytes[i]) || (i > start && is_ident_cont(bytes[i], false))) {
                i += 1;
            }
            let name = bytes_to_str(&bytes[start..i]);
            if name == "defined" {
                let mut j = i;
                while j < bytes.len() && (bytes[j] == b' ' || bytes[j] == b'\t') {
                    j += 1;
                }
                let (mac_name, after) = if j < bytes.len() && bytes[j] == b'(' {
                    j += 1;
                    while j < bytes.len() && (bytes[j] == b' ' || bytes[j] == b'\t') {
                        j += 1;
                    }
                    let s = j;
                    while j < bytes.len() && bytes[j] != b')' {
                        j += 1;
                    }
                    let name = bytes_to_str(&bytes[s..j]).trim();
                    j += 1;
                    (name, j)
                } else {
                    let s = j;
                    while j < bytes.len() && (is_ident_start(bytes[j]) || (j > s && is_ident_cont(bytes[j], false))) {
                        j += 1;
                    }
                    (bytes_to_str(&bytes[s..j]).trim(), j)
                };
                let val = if macro_table.is_defined(mac_name) { "1" } else { "0" };
                out.push_str(val);
                i = after;
                continue;
            }
            if name.starts_with("__has_") {
                let mut j = i;
                while j < bytes.len() && (bytes[j] == b' ' || bytes[j] == b'\t') {
                    j += 1;
                }
                if j < bytes.len() && bytes[j] == b'(' {
                    j += 1;
                    let (_, after) = skip_paren_content(bytes, j);
                    let val = eval_has_operator(name, expr.get(i..after).unwrap_or(""));
                    out.push_str(val);
                    i = after;
                    continue;
                }
            }
            out.push_str(name);
            continue;
        }
        out.push(bytes[i] as char);
        i += 1;
    }
    out
}

fn skip_paren_content(bytes: &[u8], mut i: usize) -> ((), usize) {
    let mut depth = 1i32;
    while i < bytes.len() && depth > 0 {
        if bytes[i] == b'"' {
            i = skip_string_literal(bytes, i);
            continue;
        }
        if bytes[i] == b'\'' {
            i = skip_char_literal(bytes, i);
            continue;
        }
        if bytes[i] == b'(' {
            depth += 1;
        } else if bytes[i] == b')' {
            depth -= 1;
        }
        i += 1;
    }
    ((), i)
}

fn eval_has_operator(op: &str, _args: &str) -> &'static str {
    match op {
        "__has_builtin" => "1",
        "__has_attribute" => "1",
        "__has_feature" | "__has_extension" => "0",
        "__has_include" | "__has_include_next" => "1",
        _ => "0",
    }
}

/// Replace remaining identifiers (except true/false) with 0 per C standard.
/// Never replace inside string literals.
pub fn replace_remaining_idents_with_zero(expr: &str) -> String {
    let bytes = expr.as_bytes();
    let mut out = String::with_capacity(expr.len());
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
        if is_ident_start(bytes[i]) {
            let start = i;
            while i < bytes.len() && (is_ident_start(bytes[i]) || (i > start && is_ident_cont(bytes[i], false))) {
                i += 1;
            }
            let name = bytes_to_str(&bytes[start..i]);
            let replacement = match name {
                "true" => "1",
                "false" => "0",
                _ => "0",
            };
            out.push_str(replacement);
            continue;
        }
        out.push(bytes[i] as char);
        i += 1;
    }
    out
}
