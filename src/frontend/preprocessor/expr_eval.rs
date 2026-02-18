//! Expression evaluation helpers for preprocessor conditionals.
//!
//! This module provides functions to resolve `defined()`, `__has_builtin()`,
//! `__has_attribute()`, `__has_include()`, and similar operators in `#if`
//! expressions, as well as replacing remaining identifiers with zero per
//! the C standard.

use super::macro_defs::MacroTable;
use super::utils::{
    bytes_to_str, is_ident_cont, is_ident_start, skip_char_literal, skip_string_literal,
};

/// List of supported compiler builtins for `__has_builtin()`.
const SUPPORTED_BUILTINS: &[&str] = &[
    "__builtin_va_start",
    "__builtin_va_end",
    "__builtin_va_arg",
    "__builtin_va_copy",
    "__builtin_offsetof",
    "__builtin_types_compatible_p",
    "__builtin_choose_expr",
    "__builtin_constant_p",
    "__builtin_expect",
    "__builtin_expect_with_probability",
    "__builtin_unreachable",
    "__builtin_trap",
    "__builtin_assume_aligned",
    "__builtin_prefetch",
    "__builtin_clz",
    "__builtin_clzl",
    "__builtin_clzll",
    "__builtin_ctz",
    "__builtin_ctzl",
    "__builtin_ctzll",
    "__builtin_popcount",
    "__builtin_popcountl",
    "__builtin_popcountll",
    "__builtin_parity",
    "__builtin_parityl",
    "__builtin_parityll",
    "__builtin_bswap16",
    "__builtin_bswap32",
    "__builtin_bswap64",
    "__builtin_ffs",
    "__builtin_ffsl",
    "__builtin_ffsll",
    "__builtin_abs",
    "__builtin_labs",
    "__builtin_llabs",
    "__builtin_huge_val",
    "__builtin_huge_valf",
    "__builtin_huge_vall",
    "__builtin_inf",
    "__builtin_inff",
    "__builtin_infl",
    "__builtin_nan",
    "__builtin_nanf",
    "__builtin_nanl",
    "__builtin_isnan",
    "__builtin_isinf",
    "__builtin_isfinite",
    "__builtin_isnormal",
    "__builtin_signbit",
    "__builtin_copysign",
    "__builtin_copysignf",
    "__builtin_copysignl",
    "__builtin_fabs",
    "__builtin_fabsf",
    "__builtin_fabsl",
    "__builtin_strlen",
    "__builtin_strcmp",
    "__builtin_strncmp",
    "__builtin_strchr",
    "__builtin_strrchr",
    "__builtin_strcpy",
    "__builtin_strncpy",
    "__builtin_strcat",
    "__builtin_strncat",
    "__builtin_memcpy",
    "__builtin_memmove",
    "__builtin_memset",
    "__builtin_memcmp",
    "__builtin_alloca",
    "__builtin_alloca_with_align",
    "__builtin_frame_address",
    "__builtin_return_address",
    "__builtin_extract_return_addr",
    "__builtin_object_size",
    "__builtin_classify_type",
    "__builtin_add_overflow",
    "__builtin_sub_overflow",
    "__builtin_mul_overflow",
    "__builtin_add_overflow_p",
    "__builtin_sub_overflow_p",
    "__builtin_mul_overflow_p",
    "__builtin_sadd_overflow",
    "__builtin_saddl_overflow",
    "__builtin_saddll_overflow",
    "__builtin_uadd_overflow",
    "__builtin_uaddl_overflow",
    "__builtin_uaddll_overflow",
    "__builtin_ssub_overflow",
    "__builtin_ssubl_overflow",
    "__builtin_ssubll_overflow",
    "__builtin_usub_overflow",
    "__builtin_usubl_overflow",
    "__builtin_usubll_overflow",
    "__builtin_smul_overflow",
    "__builtin_smull_overflow",
    "__builtin_smulll_overflow",
    "__builtin_umul_overflow",
    "__builtin_umull_overflow",
    "__builtin_umulll_overflow",
    "__builtin_cpu_init",
    "__builtin_cpu_supports",
    "__builtin_cpu_is",
    "__atomic_load",
    "__atomic_load_n",
    "__atomic_store",
    "__atomic_store_n",
    "__atomic_exchange",
    "__atomic_exchange_n",
    "__atomic_compare_exchange",
    "__atomic_compare_exchange_n",
    "__atomic_add_fetch",
    "__atomic_sub_fetch",
    "__atomic_and_fetch",
    "__atomic_or_fetch",
    "__atomic_xor_fetch",
    "__atomic_nand_fetch",
    "__atomic_fetch_add",
    "__atomic_fetch_sub",
    "__atomic_fetch_and",
    "__atomic_fetch_or",
    "__atomic_fetch_xor",
    "__atomic_fetch_nand",
    "__atomic_test_and_set",
    "__atomic_clear",
    "__atomic_thread_fence",
    "__atomic_signal_fence",
    "__atomic_always_lock_free",
    "__atomic_is_lock_free",
    "__sync_fetch_and_add",
    "__sync_fetch_and_sub",
    "__sync_fetch_and_or",
    "__sync_fetch_and_and",
    "__sync_fetch_and_xor",
    "__sync_fetch_and_nand",
    "__sync_add_and_fetch",
    "__sync_sub_and_fetch",
    "__sync_or_and_fetch",
    "__sync_and_and_fetch",
    "__sync_xor_and_fetch",
    "__sync_nand_and_fetch",
    "__sync_bool_compare_and_swap",
    "__sync_val_compare_and_swap",
    "__sync_synchronize",
    "__sync_lock_test_and_set",
    "__sync_lock_release",
];

/// List of supported GCC attributes for `__has_attribute()`.
const SUPPORTED_ATTRIBUTES: &[&str] = &[
    "aligned",
    "alloc_size",
    "always_inline",
    "artificial",
    "cold",
    "const",
    "constructor",
    "deprecated",
    "destructor",
    "error",
    "externally_visible",
    "fallthrough",
    "flatten",
    "format",
    "format_arg",
    "gnu_inline",
    "hot",
    "leaf",
    "malloc",
    "may_alias",
    "mode",
    "noclone",
    "noinline",
    "nonnull",
    "noreturn",
    "nothrow",
    "optimize",
    "packed",
    "pure",
    "returns_nonnull",
    "returns_twice",
    "section",
    "sentinel",
    "unused",
    "used",
    "visibility",
    "warn_unused_result",
    "warning",
    "weak",
    "weakref",
    "alias",
    "ifunc",
    "cleanup",
    "common",
    "nocommon",
    "no_instrument_function",
    "no_sanitize",
    "no_sanitize_address",
    "no_sanitize_thread",
    "no_sanitize_undefined",
    "no_split_stack",
    "no_stack_limit",
    "no_stack_protector",
    "regparm",
    "sseregparm",
    "force_align_arg_pointer",
    "target",
    "target_clones",
    "transparent_union",
    "tls_model",
    "vector_size",
    "selectany",
    "dllexport",
    "dllimport",
    "init_priority",
    "abi_tag",
    "assume_aligned",
    "copy",
    "designated_init",
    "nonstring",
    "scalar_storage_order",
    "symver",
    "ms_struct",
    "gcc_struct",
    "naked",
    "interrupt",
    "signal",
    "ms_abi",
    "sysv_abi",
    "stdcall",
    "fastcall",
    "thiscall",
    "ms_hook_prologue",
    "callee_pop_aggregate_return",
    "access",
    "fd_arg",
    "fd_arg_read",
    "fd_arg_write",
    "unavailable",
];

/// Check if a builtin is supported.
pub fn is_builtin_supported(name: &str) -> bool {
    SUPPORTED_BUILTINS.iter().any(|&b| b == name)
}

/// Check if an attribute is supported.
pub fn is_attribute_supported(name: &str) -> bool {
    // Handle __attribute__((name)) vs just name
    let name = name.trim_start_matches("__").trim_end_matches("__");
    SUPPORTED_ATTRIBUTES.iter().any(|&a| a == name)
}

// pf:ensures:expr_eval.resolve_defined_in_expr.defined_resolved defined(X) → 0 or 1
// pf:ensures:expr_eval.resolve_defined_in_expr.has_builtin_resolved __has_builtin(X) → 0 or 1
// pf:ensures:expr_eval.resolve_defined_in_expr.has_include_resolved __has_include(X) → 0 or 1
// pf:never:expr_eval.resolve_defined_in_expr.never_expand_arg defined() arg not expanded
/// Resolve `defined()`, `defined X`, `__has_builtin()`, `__has_attribute()`,
/// `__has_feature()`, `__has_extension()`, `__has_include()`, and `__has_include_next()`
/// in an expression, replacing them with `0` or `1`.
///
/// The `include_checker` is an optional callback to check if an include file exists.
/// If None, `__has_include` will always return 0.
pub fn resolve_defined_in_expr<F>(
    expr: &str,
    macros: &MacroTable,
    include_checker: Option<&F>,
) -> String
where
    F: Fn(&str, bool) -> bool,
{
    let bytes = expr.as_bytes();
    let mut result = String::with_capacity(expr.len());
    let mut i = 0;

    while i < bytes.len() {
        // Skip string literals
        if bytes[i] == b'"' {
            let start = i;
            i = skip_string_literal(bytes, i);
            result.push_str(&expr[start..i]);
            continue;
        }

        // Skip character literals
        if bytes[i] == b'\'' {
            let start = i;
            i = skip_char_literal(bytes, i);
            result.push_str(&expr[start..i]);
            continue;
        }

        // Check for identifier start
        if is_ident_start(bytes[i]) {
            let ident_start = i;
            while i < bytes.len() && is_ident_cont(bytes[i], false) {
                i += 1;
            }
            let ident = bytes_to_str(&bytes[ident_start..i]);

            match ident {
                "defined" => {
                    // Handle defined(X) or defined X
                    let replaced = handle_defined(&expr[i..], macros);
                    result.push_str(&replaced.0);
                    i += replaced.1;
                }
                "__has_builtin" => {
                    let replaced =
                        handle_has_function(&expr[i..], |name| is_builtin_supported(name));
                    result.push_str(&replaced.0);
                    i += replaced.1;
                }
                "__has_attribute" | "__has_c_attribute" => {
                    let replaced =
                        handle_has_function(&expr[i..], |name| is_attribute_supported(name));
                    result.push_str(&replaced.0);
                    i += replaced.1;
                }
                "__has_feature" | "__has_extension" => {
                    // Always return 0 for these (no Clang features modeled)
                    let replaced = handle_has_function(&expr[i..], |_| false);
                    result.push_str(&replaced.0);
                    i += replaced.1;
                }
                "__has_include" => {
                    let replaced = handle_has_include(&expr[i..], include_checker, false);
                    result.push_str(&replaced.0);
                    i += replaced.1;
                }
                "__has_include_next" => {
                    let replaced = handle_has_include(&expr[i..], include_checker, true);
                    result.push_str(&replaced.0);
                    i += replaced.1;
                }
                "__has_warning" => {
                    // Always return 0 (no warning flags modeled)
                    let replaced = handle_has_function(&expr[i..], |_| false);
                    result.push_str(&replaced.0);
                    i += replaced.1;
                }
                _ => {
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

/// Handle `defined(X)` or `defined X` syntax.
/// Returns (replacement, bytes_consumed_after_ident).
fn handle_defined(rest: &str, macros: &MacroTable) -> (String, usize) {
    let bytes = rest.as_bytes();
    let mut i = 0;

    // Skip whitespace
    while i < bytes.len() && bytes[i].is_ascii_whitespace() {
        i += 1;
    }

    if i >= bytes.len() {
        return ("0".to_string(), i);
    }

    // Check for parenthesized form: defined(X)
    if bytes[i] == b'(' {
        i += 1;

        // Skip whitespace inside parens
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }

        // Get identifier
        if i < bytes.len() && is_ident_start(bytes[i]) {
            let ident_start = i;
            while i < bytes.len() && is_ident_cont(bytes[i], false) {
                i += 1;
            }
            let ident = bytes_to_str(&bytes[ident_start..i]);
            let is_defined = macros.is_defined(ident);

            // Skip whitespace and closing paren
            while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            if i < bytes.len() && bytes[i] == b')' {
                i += 1;
            }

            return (if is_defined { "1" } else { "0" }.to_string(), i);
        }

        return ("0".to_string(), i);
    }

    // Non-parenthesized form: defined X
    if is_ident_start(bytes[i]) {
        let ident_start = i;
        while i < bytes.len() && is_ident_cont(bytes[i], false) {
            i += 1;
        }
        let ident = bytes_to_str(&bytes[ident_start..i]);
        let is_defined = macros.is_defined(ident);
        return (if is_defined { "1" } else { "0" }.to_string(), i);
    }

    ("0".to_string(), i)
}

/// Handle `__has_*(X)` syntax with a custom checker function.
/// Returns (replacement, bytes_consumed_after_ident).
fn handle_has_function<F>(rest: &str, checker: F) -> (String, usize)
where
    F: Fn(&str) -> bool,
{
    let bytes = rest.as_bytes();
    let mut i = 0;

    // Skip whitespace
    while i < bytes.len() && bytes[i].is_ascii_whitespace() {
        i += 1;
    }

    // Require opening paren
    if i >= bytes.len() || bytes[i] != b'(' {
        return ("0".to_string(), i);
    }
    i += 1;

    // Skip whitespace inside parens
    while i < bytes.len() && bytes[i].is_ascii_whitespace() {
        i += 1;
    }

    // Get the argument (identifier)
    if i < bytes.len() && is_ident_start(bytes[i]) {
        let ident_start = i;
        while i < bytes.len() && is_ident_cont(bytes[i], false) {
            i += 1;
        }
        let ident = bytes_to_str(&bytes[ident_start..i]);
        let result = checker(ident);

        // Skip whitespace and closing paren
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i < bytes.len() && bytes[i] == b')' {
            i += 1;
        }

        return (if result { "1" } else { "0" }.to_string(), i);
    }

    // Find closing paren for invalid case
    let mut depth = 1;
    while i < bytes.len() && depth > 0 {
        if bytes[i] == b'(' {
            depth += 1;
        } else if bytes[i] == b')' {
            depth -= 1;
        }
        i += 1;
    }

    ("0".to_string(), i)
}

/// Handle `__has_include(<file>)` or `__has_include("file")` syntax.
/// Returns (replacement, bytes_consumed_after_ident).
fn handle_has_include<F>(rest: &str, include_checker: Option<&F>, is_next: bool) -> (String, usize)
where
    F: Fn(&str, bool) -> bool,
{
    let bytes = rest.as_bytes();
    let mut i = 0;

    // Skip whitespace
    while i < bytes.len() && bytes[i].is_ascii_whitespace() {
        i += 1;
    }

    // Require opening paren
    if i >= bytes.len() || bytes[i] != b'(' {
        return ("0".to_string(), i);
    }
    i += 1;

    // Skip whitespace inside parens
    while i < bytes.len() && bytes[i].is_ascii_whitespace() {
        i += 1;
    }

    if i >= bytes.len() {
        return ("0".to_string(), i);
    }

    // Get the include path
    let (path, is_system, consumed) = if bytes[i] == b'<' {
        // System include: <file>
        i += 1;
        let path_start = i;
        while i < bytes.len() && bytes[i] != b'>' {
            i += 1;
        }
        let path = bytes_to_str(&bytes[path_start..i]).to_string();
        if i < bytes.len() {
            i += 1; // skip >
        }
        (path, true, i)
    } else if bytes[i] == b'"' {
        // Quoted include: "file"
        i += 1;
        let path_start = i;
        while i < bytes.len() && bytes[i] != b'"' {
            // Handle escape sequences in quoted path (rare but possible)
            if bytes[i] == b'\\' && i + 1 < bytes.len() {
                i += 2;
            } else {
                i += 1;
            }
        }
        let path = bytes_to_str(&bytes[path_start..i]).to_string();
        if i < bytes.len() {
            i += 1; // skip "
        }
        (path, false, i)
    } else {
        // Invalid syntax
        return ("0".to_string(), i);
    };

    // Skip whitespace and closing paren
    let mut j = consumed;
    while j < bytes.len() && bytes[j].is_ascii_whitespace() {
        j += 1;
    }
    if j < bytes.len() && bytes[j] == b')' {
        j += 1;
    }

    // Check if include exists
    let exists = if let Some(checker) = include_checker {
        // For __has_include_next, we need special handling but we approximate
        // by checking if the file exists in system paths
        checker(&path, is_system || is_next)
    } else {
        // No checker provided, assume not found
        false
    };

    (if exists { "1" } else { "0" }.to_string(), j)
}

// pf:ensures:expr_eval.replace_remaining_idents_with_zero.per_standard unknown → 0
// pf:never:expr_eval.replace_remaining_idents_with_zero.never_replace_in_strings
/// Replace remaining identifiers with `0` per C standard.
/// Identifiers `true` and `false` are handled specially (1 and 0 respectively).
/// This should be called after macro expansion on `#if` expressions.
pub fn replace_remaining_idents_with_zero(expr: &str) -> String {
    let bytes = expr.as_bytes();
    let mut result = String::with_capacity(expr.len());
    let mut i = 0;

    while i < bytes.len() {
        // Skip string literals (should not contain identifiers to replace)
        if bytes[i] == b'"' {
            let start = i;
            i = skip_string_literal(bytes, i);
            result.push_str(&expr[start..i]);
            continue;
        }

        // Skip character literals
        if bytes[i] == b'\'' {
            let start = i;
            i = skip_char_literal(bytes, i);
            result.push_str(&expr[start..i]);
            continue;
        }

        // Check for identifier start
        if is_ident_start(bytes[i]) {
            let ident_start = i;
            while i < bytes.len() && is_ident_cont(bytes[i], false) {
                i += 1;
            }
            let ident = bytes_to_str(&bytes[ident_start..i]);

            // Handle special identifiers
            match ident {
                "true" => result.push('1'),
                "false" => result.push('0'),
                // Check if it looks like a number (could be hex suffix like ULL)
                _ if ident.chars().all(|c| {
                    c.is_ascii_digit()
                        || c == 'x'
                        || c == 'X'
                        || ('a'..='f').contains(&c)
                        || ('A'..='F').contains(&c)
                        || c == 'u'
                        || c == 'U'
                        || c == 'l'
                        || c == 'L'
                }) =>
                {
                    // Keep as-is (part of a number)
                    result.push_str(ident);
                }
                // Unknown identifier → 0
                _ => result.push('0'),
            }
            continue;
        }

        // Regular character
        result.push(bytes[i] as char);
        i += 1;
    }

    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_macro_table() -> MacroTable {
        let mut macros = MacroTable::new();
        macros.define("FOO", "1");
        macros.define("BAR", "2");
        macros
    }

    #[test]
    fn test_resolve_defined_parens() {
        let macros = make_macro_table();
        let result =
            resolve_defined_in_expr::<fn(&str, bool) -> bool>("defined(FOO)", &macros, None);
        assert_eq!(result, "1");

        let result =
            resolve_defined_in_expr::<fn(&str, bool) -> bool>("defined(BAZ)", &macros, None);
        assert_eq!(result, "0");
    }

    #[test]
    fn test_resolve_defined_no_parens() {
        let macros = make_macro_table();
        let result =
            resolve_defined_in_expr::<fn(&str, bool) -> bool>("defined FOO", &macros, None);
        assert_eq!(result, "1");

        let result =
            resolve_defined_in_expr::<fn(&str, bool) -> bool>("defined BAZ", &macros, None);
        assert_eq!(result, "0");
    }

    #[test]
    fn test_resolve_defined_in_expression() {
        let macros = make_macro_table();
        let result = resolve_defined_in_expr::<fn(&str, bool) -> bool>(
            "defined(FOO) && defined(BAR)",
            &macros,
            None,
        );
        assert_eq!(result, "1 && 1");

        let result =
            resolve_defined_in_expr::<fn(&str, bool) -> bool>("!defined(BAZ)", &macros, None);
        assert_eq!(result, "!0");
    }

    #[test]
    fn test_has_builtin() {
        let macros = make_macro_table();
        let result = resolve_defined_in_expr::<fn(&str, bool) -> bool>(
            "__has_builtin(__builtin_va_start)",
            &macros,
            None,
        );
        assert_eq!(result, "1");

        let result = resolve_defined_in_expr::<fn(&str, bool) -> bool>(
            "__has_builtin(__builtin_nonexistent)",
            &macros,
            None,
        );
        assert_eq!(result, "0");
    }

    #[test]
    fn test_has_attribute() {
        let macros = make_macro_table();
        let result = resolve_defined_in_expr::<fn(&str, bool) -> bool>(
            "__has_attribute(aligned)",
            &macros,
            None,
        );
        assert_eq!(result, "1");

        let result = resolve_defined_in_expr::<fn(&str, bool) -> bool>(
            "__has_attribute(nonexistent)",
            &macros,
            None,
        );
        assert_eq!(result, "0");
    }

    #[test]
    fn test_has_include() {
        let macros = make_macro_table();

        // With no checker, always returns 0
        let result = resolve_defined_in_expr::<fn(&str, bool) -> bool>(
            "__has_include(<stdio.h>)",
            &macros,
            None,
        );
        assert_eq!(result, "0");

        // With a checker that always returns true
        let checker = |_path: &str, _is_system: bool| true;
        let result = resolve_defined_in_expr("__has_include(<stdio.h>)", &macros, Some(&checker));
        assert_eq!(result, "1");

        let result =
            resolve_defined_in_expr("__has_include(\"myfile.h\")", &macros, Some(&checker));
        assert_eq!(result, "1");
    }

    #[test]
    fn test_replace_remaining_idents() {
        assert_eq!(replace_remaining_idents_with_zero("FOO + BAR"), "0 + 0");
        assert_eq!(replace_remaining_idents_with_zero("true"), "1");
        assert_eq!(replace_remaining_idents_with_zero("false"), "0");
        assert_eq!(replace_remaining_idents_with_zero("1 + 2"), "1 + 2");
        assert_eq!(replace_remaining_idents_with_zero("0xFF"), "0xFF");
    }

    #[test]
    fn test_string_literals_preserved() {
        let macros = make_macro_table();
        let result =
            resolve_defined_in_expr::<fn(&str, bool) -> bool>("\"defined(FOO)\"", &macros, None);
        assert_eq!(result, "\"defined(FOO)\"");

        assert_eq!(
            replace_remaining_idents_with_zero("\"FOO BAR\""),
            "\"FOO BAR\""
        );
    }

    #[test]
    fn test_complex_expression() {
        let macros = make_macro_table();
        let result = resolve_defined_in_expr::<fn(&str, bool) -> bool>(
            "defined(FOO) && __has_builtin(__builtin_clz) || !defined(BAZ)",
            &macros,
            None,
        );
        assert_eq!(result, "1 && 1 || !0");
    }

    #[test]
    fn test_is_builtin_supported() {
        assert!(is_builtin_supported("__builtin_va_start"));
        assert!(is_builtin_supported("__builtin_clz"));
        assert!(is_builtin_supported("__atomic_load"));
        assert!(!is_builtin_supported("__builtin_fake"));
    }

    #[test]
    fn test_is_attribute_supported() {
        assert!(is_attribute_supported("aligned"));
        assert!(is_attribute_supported("__aligned__"));
        assert!(is_attribute_supported("noreturn"));
        assert!(!is_attribute_supported("fake_attribute"));
    }
}
