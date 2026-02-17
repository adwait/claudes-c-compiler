//! Predefined macros: __STDC__, __GNUC__, __x86_64__, etc., and set_target().

use crate::frontend::preprocessor::macro_defs::{MacroDef, MacroTable};

pub fn define_predefined_macros(table: &mut MacroTable) {
    let standard = [
        ("__STDC__", "1"),
        ("__STDC_VERSION__", "201710L"),
        ("__STDC_HOSTED__", "1"),
    ];
    let gcc = [
        ("__GNUC__", "14"),
        ("__GNUC_MINOR__", "2"),
        ("__GNUC_PATCHLEVEL__", "0"),
        ("__VERSION__", "\"14.2.0\""),
        ("__GNUC_STDC_INLINE__", "1"),
    ];
    let platform = [
        ("__linux__", "1"),
        ("__unix__", "1"),
        ("__ELF__", "1"),
        ("__LP64__", "1"),
    ];
    let sizeof = [
        ("__SIZEOF_POINTER__", "8"),
        ("__SIZEOF_INT__", "4"),
        ("__SIZEOF_LONG__", "8"),
        ("__SIZEOF_LONG_LONG__", "8"),
        ("__SIZEOF_SHORT__", "2"),
        ("__SIZEOF_CHAR__", "1"),
        ("__SIZEOF_FLOAT__", "4"),
        ("__SIZEOF_DOUBLE__", "8"),
        ("__SIZEOF_LONG_DOUBLE__", "16"),
        ("__SIZEOF_SIZE_T__", "8"),
        ("__SIZEOF_PTRDIFF_T__", "8"),
    ];
    let limits = [
        ("__INT_MAX__", "2147483647"),
        ("__LONG_MAX__", "9223372036854775807L"),
        ("__SIZE_MAX__", "18446744073709551615UL"),
    ];
    for (name, value) in standard
        .iter()
        .chain(gcc.iter())
        .chain(platform.iter())
        .chain(sizeof.iter())
        .chain(limits.iter())
    {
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

/// Architecture-specific macros. Undefine previous target macros before defining new ones.
pub fn set_target_macros(table: &mut MacroTable, target: &str) {
    let arch_macros: &[&str] = match target {
        "x86_64" | "amd64" => &["__x86_64__", "__amd64__", "__x86_64", "__amd64", "__SSE__", "__SSE2__", "__MMX__"],
        "aarch64" | "arm64" => &["__aarch64__", "__ARM_NEON", "__ARM_NEON__", "__LP64__"],
        "riscv64" => &["__riscv", "__riscv__", "__riscv_64", "__LP64__"],
        "i686" | "i386" => &["__i386__", "__i386", "__i686__", "__i686", "__SSE__", "__SSE2__", "__MMX__"],
        _ => &[],
    };
    for &name in arch_macros {
        table.insert(
            name.to_string(),
            MacroDef {
                name: name.to_string(),
                is_function_like: false,
                params: vec![],
                is_variadic: false,
                has_named_variadic: false,
                body: "1".to_string(),
            },
        );
    }
}

pub fn set_pic(table: &mut MacroTable, enabled: bool) {
    if enabled {
        table.insert(
            "__PIC__".to_string(),
            MacroDef {
                name: "__PIC__".to_string(),
                is_function_like: false,
                params: vec![],
                is_variadic: false,
                has_named_variadic: false,
                body: "1".to_string(),
            },
        );
        table.insert(
            "__pic__".to_string(),
            MacroDef {
                name: "__pic__".to_string(),
                is_function_like: false,
                params: vec![],
                is_variadic: false,
                has_named_variadic: false,
                body: "1".to_string(),
            },
        );
    } else {
        table.remove("__PIC__");
        table.remove("__pic__");
    }
}

pub fn set_optimize(table: &mut MacroTable, optimize: bool, optimize_size: bool) {
    if optimize {
        table.insert(
            "__OPTIMIZE__".to_string(),
            MacroDef {
                name: "__OPTIMIZE__".to_string(),
                is_function_like: false,
                params: vec![],
                is_variadic: false,
                has_named_variadic: false,
                body: "1".to_string(),
            },
        );
    } else {
        table.remove("__OPTIMIZE__");
    }
    if optimize_size {
        table.insert(
            "__OPTIMIZE_SIZE__".to_string(),
            MacroDef {
                name: "__OPTIMIZE_SIZE__".to_string(),
                is_function_like: false,
                params: vec![],
                is_variadic: false,
                has_named_variadic: false,
                body: "1".to_string(),
            },
        );
    } else {
        table.remove("__OPTIMIZE_SIZE__");
    }
}

pub fn set_gnu89_inline(table: &mut MacroTable, gnu89: bool) {
    table.remove("__GNUC_STDC_INLINE__");
    table.remove("__GNUC_GNU_INLINE__");
    let (name, body) = if gnu89 {
        ("__GNUC_GNU_INLINE__", "1")
    } else {
        ("__GNUC_STDC_INLINE__", "1")
    };
    table.insert(
        name.to_string(),
        MacroDef {
            name: name.to_string(),
            is_function_like: false,
            params: vec![],
            is_variadic: false,
            has_named_variadic: false,
            body: body.to_string(),
        },
    );
}

pub fn set_sse_macros(table: &mut MacroTable, no_sse: bool) {
    if no_sse {
        table.remove("__SSE__");
        table.remove("__SSE2__");
        table.remove("__MMX__");
    } else {
        for name in &["__SSE__", "__SSE2__", "__MMX__"] {
            table.insert(
                (*name).to_string(),
                MacroDef {
                    name: (*name).to_string(),
                    is_function_like: false,
                    params: vec![],
                    is_variadic: false,
                    has_named_variadic: false,
                    body: "1".to_string(),
                },
            );
        }
    }
}

pub fn set_extended_simd_macros(
    table: &mut MacroTable,
    sse3: bool,
    ssse3: bool,
    sse4_1: bool,
    sse4_2: bool,
    avx: bool,
    avx2: bool,
) {
    let flags = [
        ("__SSE3__", sse3),
        ("__SSSE3__", ssse3),
        ("__SSE4_1__", sse4_1),
        ("__SSE4_2__", sse4_2),
        ("__AVX__", avx),
        ("__AVX2__", avx2),
    ];
    for (name, on) in flags {
        if on {
            table.insert(
                name.to_string(),
                MacroDef {
                    name: name.to_string(),
                    is_function_like: false,
                    params: vec![],
                    is_variadic: false,
                    has_named_variadic: false,
                    body: "1".to_string(),
                },
            );
        } else {
            table.remove(name);
        }
    }
}

pub fn set_strict_ansi(table: &mut MacroTable, strict: bool) {
    if strict {
        table.insert(
            "__STRICT_ANSI__".to_string(),
            MacroDef {
                name: "__STRICT_ANSI__".to_string(),
                is_function_like: false,
                params: vec![],
                is_variadic: false,
                has_named_variadic: false,
                body: "1".to_string(),
            },
        );
    } else {
        table.remove("__STRICT_ANSI__");
    }
}

pub fn set_riscv_abi(_table: &mut MacroTable, _abi: &str) {}
pub fn set_riscv_march(_table: &mut MacroTable, _march: &str) {}

/// Return path to bundled include directory if available.
pub fn bundled_include_dir() -> Option<std::path::PathBuf> {
    None
}
