//! Builtin macro definitions for standard headers (<limits.h>, <stdint.h>, etc.).

use crate::frontend::preprocessor::macro_defs::{MacroDef, MacroTable};

pub fn define_limits_macros(table: &mut MacroTable) {
    let limits = [
        ("CHAR_BIT", "8"),
        ("INT_MAX", "2147483647"),
        ("INT_MIN", "-2147483648"),
        ("LONG_MAX", "9223372036854775807L"),
        ("LONG_MIN", "-9223372036854775808L"),
        ("LLONG_MAX", "9223372036854775807LL"),
        ("LLONG_MIN", "-9223372036854775808LL"),
        ("UINT_MAX", "4294967295U"),
        ("ULONG_MAX", "18446744073709551615UL"),
        ("ULLONG_MAX", "18446744073709551615ULL"),
        ("SCHAR_MAX", "127"),
        ("SCHAR_MIN", "-128"),
        ("UCHAR_MAX", "255"),
        ("SHRT_MAX", "32767"),
        ("SHRT_MIN", "-32768"),
        ("USHRT_MAX", "65535"),
    ];
    for (name, value) in limits {
        table.insert(
            name.to_string(),
            MacroDef {
                name: name.to_string(),
                is_function_like: false,
                params: vec![],
                is_variadic: false,
                has_named_variadic: false,
                body: value.to_string(),
            },
        );
    }
}

pub fn define_stdint_macros(table: &mut MacroTable) {
    let stdint = [
        ("INT8_MIN", "-128"),
        ("INT8_MAX", "127"),
        ("UINT8_MAX", "255"),
        ("INT16_MIN", "-32768"),
        ("INT16_MAX", "32767"),
        ("UINT16_MAX", "65535"),
        ("INT32_MIN", "-2147483648"),
        ("INT32_MAX", "2147483647"),
        ("UINT32_MAX", "4294967295U"),
        ("INT64_MIN", "-9223372036854775808LL"),
        ("INT64_MAX", "9223372036854775807LL"),
        ("UINT64_MAX", "18446744073709551615ULL"),
        ("INTPTR_MIN", "-9223372036854775808LL"),
        ("INTPTR_MAX", "9223372036854775807LL"),
        ("UINTPTR_MAX", "18446744073709551615ULL"),
        ("SIZE_MAX", "18446744073709551615ULL"),
        ("PTRDIFF_MIN", "-9223372036854775808LL"),
        ("PTRDIFF_MAX", "9223372036854775807LL"),
    ];
    for (name, value) in stdint {
        table.insert(
            name.to_string(),
            MacroDef {
                name: name.to_string(),
                is_function_like: false,
                params: vec![],
                is_variadic: false,
                has_named_variadic: false,
                body: value.to_string(),
            },
        );
    }
    define_stdint_suffix_macros(table);
}

fn define_stdint_suffix_macros(table: &mut MacroTable) {
    let suffix = [
        ("INT8_C", "L"),
        ("UINT8_C", "UL"),
        ("INT16_C", "L"),
        ("UINT16_C", "UL"),
        ("INT32_C", "L"),
        ("UINT32_C", "UL"),
        ("INT64_C", "LL"),
        ("UINT64_C", "ULL"),
        ("INTMAX_C", "LL"),
        ("UINTMAX_C", "ULL"),
    ];
    for (name, suf) in suffix {
        let body = format!("x ## {}", suf);
        table.insert(
            name.to_string(),
            MacroDef {
                name: name.to_string(),
                is_function_like: true,
                params: vec!["x".to_string()],
                is_variadic: false,
                has_named_variadic: false,
                body,
            },
        );
    }
}

pub fn define_stddef_macros(table: &mut MacroTable) {
    table.insert(
        "NULL".to_string(),
        MacroDef {
            name: "NULL".to_string(),
            is_function_like: false,
            params: vec![],
            is_variadic: false,
            has_named_variadic: false,
            body: "((void*)0)".to_string(),
        },
    );
}

pub fn define_stdbool_macros(table: &mut MacroTable) {
    for (name, value) in [("bool", "_Bool"), ("true", "1"), ("false", "0")] {
        table.insert(
            name.to_string(),
            MacroDef {
                name: name.to_string(),
                is_function_like: false,
                params: vec![],
                is_variadic: false,
                has_named_variadic: false,
                body: value.to_string(),
            },
        );
    }
}

pub fn define_all_builtin_macros(table: &mut MacroTable) {
    define_limits_macros(table);
    define_stdint_macros(table);
    define_stddef_macros(table);
    define_stdbool_macros(table);
}
