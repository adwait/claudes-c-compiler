//! Predefined macros for different architectures and configurations.
//!
//! This module provides the ~200 predefined macros that are automatically
//! defined when the preprocessor starts, including standard C macros,
//! platform macros, GCC compatibility macros, sizeof macros, type limits,
//! and architecture-specific macros.

use super::builtin_macros::define_all_builtin_macros;
use super::macro_defs::MacroTable;
use std::path::PathBuf;

/// Static date/time for deterministic builds.
const STATIC_DATE: &str = "\"Jan  1 2024\"";
const STATIC_TIME: &str = "\"00:00:00\"";

// pf:ensures:predefined_macros.define_predefined_macros.standard_c __STDC__, etc.
// pf:ensures:predefined_macros.define_predefined_macros.gcc_compat __GNUC__=14, etc.
// pf:ensures:predefined_macros.define_predefined_macros.sizeof __SIZEOF_* macros
/// Define all predefined macros.
pub fn define_predefined_macros(macros: &mut MacroTable) {
    // Standard C macros
    define_standard_c_macros(macros);

    // GCC compatibility macros
    define_gcc_compat_macros(macros);

    // Platform macros (Linux/ELF by default)
    define_platform_macros(macros);

    // Default architecture is x86_64
    define_x86_64_macros(macros);

    // sizeof macros
    define_sizeof_macros(macros);

    // Type limit macros
    define_type_limit_macros(macros);

    // Type name macros
    define_type_name_macros(macros);

    // Float characteristics
    define_float_characteristics(macros);

    // Atomic lock-free macros
    define_atomic_macros(macros);

    // Date and time (static values)
    macros.define("__DATE__", STATIC_DATE);
    macros.define("__TIME__", STATIC_TIME);
    macros.define("__TIMESTAMP__", "\"Mon Jan  1 00:00:00 2024\"");

    // Builtin macro fallbacks for standard headers
    define_all_builtin_macros(macros);
}

/// Define standard C macros.
fn define_standard_c_macros(macros: &mut MacroTable) {
    macros.define("__STDC__", "1");
    macros.define("__STDC_VERSION__", "201710L"); // C17
    macros.define("__STDC_HOSTED__", "1");
    macros.define("__STDC_UTF_16__", "1");
    macros.define("__STDC_UTF_32__", "1");
}

/// Define GCC compatibility macros.
fn define_gcc_compat_macros(macros: &mut MacroTable) {
    // GCC version (claims GCC 14.2)
    macros.define("__GNUC__", "14");
    macros.define("__GNUC_MINOR__", "2");
    macros.define("__GNUC_PATCHLEVEL__", "0");
    macros.define("__VERSION__", "\"14.2.0 (ccc)\"");

    // GCC feature macros
    macros.define("__GNUC_STDC_INLINE__", "1");
    macros.define("__GCC_HAVE_SYNC_COMPARE_AND_SWAP_1", "1");
    macros.define("__GCC_HAVE_SYNC_COMPARE_AND_SWAP_2", "1");
    macros.define("__GCC_HAVE_SYNC_COMPARE_AND_SWAP_4", "1");
    macros.define("__GCC_HAVE_SYNC_COMPARE_AND_SWAP_8", "1");
    macros.define("__GCC_HAVE_SYNC_COMPARE_AND_SWAP_16", "1");

    // Other GCC-style macros
    macros.define("__FINITE_MATH_ONLY__", "0");
    macros.define("__NO_MATH_ERRNO__", "0");
    macros.define("__GCC_IEC_559", "2");
    macros.define("__GCC_IEC_559_COMPLEX", "2");
    macros.define("__STDC_IEC_559__", "1");
    macros.define("__STDC_IEC_559_COMPLEX__", "1");

    // Register size indicator
    macros.define("__REGISTER_PREFIX__", "");
    macros.define("__USER_LABEL_PREFIX__", "");

    // Language standard macros
    macros.define("__STDC_NO_THREADS__", "1"); // No C11 threads support
}

/// Define platform macros (Linux/Unix/ELF).
fn define_platform_macros(macros: &mut MacroTable) {
    // Linux
    macros.define("__linux__", "1");
    macros.define("__linux", "1");
    macros.define("linux", "1");
    macros.define("__gnu_linux__", "1");

    // Unix
    macros.define("__unix__", "1");
    macros.define("__unix", "1");
    macros.define("unix", "1");

    // ELF
    macros.define("__ELF__", "1");

    // LP64 model
    macros.define("__LP64__", "1");
    macros.define("_LP64", "1");
}

/// Define x86_64 architecture macros.
fn define_x86_64_macros(macros: &mut MacroTable) {
    // Architecture
    macros.define("__x86_64__", "1");
    macros.define("__x86_64", "1");
    macros.define("__amd64__", "1");
    macros.define("__amd64", "1");
    macros.define("__k8__", "1");

    // SIMD
    macros.define("__SSE__", "1");
    macros.define("__SSE2__", "1");
    macros.define("__SSE_MATH__", "1");
    macros.define("__SSE2_MATH__", "1");
    macros.define("__MMX__", "1");

    // Floating point
    macros.define("__FLOAT_WORD_ORDER__", "__ORDER_LITTLE_ENDIAN__");

    // Code model
    macros.define("__code_model_small__", "1");
}

/// Define aarch64 architecture macros.
fn define_aarch64_macros(macros: &mut MacroTable) {
    macros.define("__aarch64__", "1");
    macros.define("__arm64__", "1");
    macros.define("__ARM_64BIT_STATE", "1");
    macros.define("__ARM_ARCH", "8");
    macros.define("__ARM_ARCH_8A", "1");
    macros.define("__ARM_ARCH_ISA_A64", "1");
    macros.define("__ARM_ARCH_PROFILE", "'A'");
    macros.define("__ARM_NEON", "1");
    macros.define("__ARM_NEON__", "1");
    macros.define("__ARM_FEATURE_UNALIGNED", "1");
    macros.define("__ARM_FEATURE_FMA", "1");
    macros.define("__ARM_FP", "0x0E");
    macros.define("__ARM_PCS_AAPCS64", "1");
    macros.define("__ARM_SIZEOF_WCHAR_T", "4");
    macros.define("__ARM_SIZEOF_MINIMAL_ENUM", "4");
    macros.define("__ARM_FEATURE_IDIV", "1");
    macros.define("__ARM_FEATURE_CLZ", "1");
    macros.define("__ARM_FEATURE_NUMERIC_MAXMIN", "1");

    // Floating point
    macros.define("__FLOAT_WORD_ORDER__", "__ORDER_LITTLE_ENDIAN__");
}

/// Define riscv64 architecture macros.
fn define_riscv64_macros(macros: &mut MacroTable) {
    macros.define("__riscv", "1");
    macros.define("__riscv__", "1");
    macros.define("__riscv_xlen", "64");
    macros.define("__riscv_float_abi_double", "1");
    macros.define("__riscv_flen", "64");
    macros.define("__riscv_div", "1");
    macros.define("__riscv_mul", "1");
    macros.define("__riscv_muldiv", "1");
    macros.define("__riscv_fdiv", "1");
    macros.define("__riscv_fsqrt", "1");
    macros.define("__riscv_atomic", "1");
    macros.define("__riscv_a", "1");
    macros.define("__riscv_c", "1");
    macros.define("__riscv_compressed", "1");
    macros.define("__riscv_d", "1");
    macros.define("__riscv_f", "1");
    macros.define("__riscv_i", "1");
    macros.define("__riscv_m", "1");
    macros.define("__riscv_zicsr", "2000000");
    macros.define("__riscv_zifencei", "2000000");

    // Floating point
    macros.define("__FLOAT_WORD_ORDER__", "__ORDER_LITTLE_ENDIAN__");
}

/// Define i686 (32-bit x86) architecture macros.
fn define_i686_macros(macros: &mut MacroTable) {
    macros.define("__i386__", "1");
    macros.define("__i386", "1");
    macros.define("i386", "1");
    macros.define("__i686__", "1");
    macros.define("__i686", "1");

    // No LP64
    macros.define("__ILP32__", "1");
    macros.define("_ILP32", "1");

    // Floating point
    macros.define("__FLOAT_WORD_ORDER__", "__ORDER_LITTLE_ENDIAN__");
}

/// Define sizeof macros.
fn define_sizeof_macros(macros: &mut MacroTable) {
    // LP64 model sizes
    macros.define("__SIZEOF_POINTER__", "8");
    macros.define("__SIZEOF_SIZE_T__", "8");
    macros.define("__SIZEOF_PTRDIFF_T__", "8");

    macros.define("__SIZEOF_SHORT__", "2");
    macros.define("__SIZEOF_INT__", "4");
    macros.define("__SIZEOF_LONG__", "8");
    macros.define("__SIZEOF_LONG_LONG__", "8");

    macros.define("__SIZEOF_FLOAT__", "4");
    macros.define("__SIZEOF_DOUBLE__", "8");
    macros.define("__SIZEOF_LONG_DOUBLE__", "16");

    macros.define("__SIZEOF_FLOAT80__", "16");
    macros.define("__SIZEOF_FLOAT128__", "16");

    macros.define("__SIZEOF_INT128__", "16");
    macros.define("__SIZEOF_WCHAR_T__", "4");
    macros.define("__SIZEOF_WINT_T__", "4");
}

/// Define sizeof macros for 32-bit targets.
fn define_sizeof_macros_32bit(macros: &mut MacroTable) {
    macros.define("__SIZEOF_POINTER__", "4");
    macros.define("__SIZEOF_SIZE_T__", "4");
    macros.define("__SIZEOF_PTRDIFF_T__", "4");

    macros.define("__SIZEOF_SHORT__", "2");
    macros.define("__SIZEOF_INT__", "4");
    macros.define("__SIZEOF_LONG__", "4");
    macros.define("__SIZEOF_LONG_LONG__", "8");

    macros.define("__SIZEOF_FLOAT__", "4");
    macros.define("__SIZEOF_DOUBLE__", "8");
    macros.define("__SIZEOF_LONG_DOUBLE__", "12"); // x87 80-bit with padding

    macros.define("__SIZEOF_WCHAR_T__", "4");
    macros.define("__SIZEOF_WINT_T__", "4");
}

/// Define type limit macros.
fn define_type_limit_macros(macros: &mut MacroTable) {
    // Signed maxima
    macros.define("__SCHAR_MAX__", "127");
    macros.define("__SHRT_MAX__", "32767");
    macros.define("__INT_MAX__", "2147483647");
    macros.define("__LONG_MAX__", "9223372036854775807L");
    macros.define("__LONG_LONG_MAX__", "9223372036854775807LL");

    // Unsigned maxima (via -1 cast to unsigned)
    // GCC defines these with suffix

    // Size types
    macros.define("__SIZE_MAX__", "18446744073709551615UL");
    macros.define("__PTRDIFF_MAX__", "9223372036854775807L");

    // Character types
    macros.define("__WCHAR_MAX__", "2147483647");
    macros.define("__WCHAR_MIN__", "(-__WCHAR_MAX__ - 1)");
    macros.define("__WINT_MAX__", "4294967295U");
    macros.define("__WINT_MIN__", "0U");

    // Signal atomic type
    macros.define("__SIG_ATOMIC_MAX__", "2147483647");
    macros.define("__SIG_ATOMIC_MIN__", "(-__SIG_ATOMIC_MAX__ - 1)");

    // Intmax/Intptr
    macros.define("__INTMAX_MAX__", "9223372036854775807L");
    macros.define("__UINTMAX_MAX__", "18446744073709551615UL");
    macros.define("__INTPTR_MAX__", "9223372036854775807L");
    macros.define("__UINTPTR_MAX__", "18446744073709551615UL");

    // Fixed-width types
    macros.define("__INT8_MAX__", "127");
    macros.define("__INT16_MAX__", "32767");
    macros.define("__INT32_MAX__", "2147483647");
    macros.define("__INT64_MAX__", "9223372036854775807L");
    macros.define("__UINT8_MAX__", "255");
    macros.define("__UINT16_MAX__", "65535");
    macros.define("__UINT32_MAX__", "4294967295U");
    macros.define("__UINT64_MAX__", "18446744073709551615UL");
}

/// Define type limit macros for 32-bit targets.
fn define_type_limit_macros_32bit(macros: &mut MacroTable) {
    macros.define("__SCHAR_MAX__", "127");
    macros.define("__SHRT_MAX__", "32767");
    macros.define("__INT_MAX__", "2147483647");
    macros.define("__LONG_MAX__", "2147483647L");
    macros.define("__LONG_LONG_MAX__", "9223372036854775807LL");

    macros.define("__SIZE_MAX__", "4294967295U");
    macros.define("__PTRDIFF_MAX__", "2147483647");

    macros.define("__INTMAX_MAX__", "9223372036854775807LL");
    macros.define("__UINTMAX_MAX__", "18446744073709551615ULL");
    macros.define("__INTPTR_MAX__", "2147483647");
    macros.define("__UINTPTR_MAX__", "4294967295U");
}

/// Define type name macros.
fn define_type_name_macros(macros: &mut MacroTable) {
    // LP64 type names
    macros.define("__SIZE_TYPE__", "long unsigned int");
    macros.define("__PTRDIFF_TYPE__", "long int");
    macros.define("__WCHAR_TYPE__", "int");
    macros.define("__WINT_TYPE__", "unsigned int");
    macros.define("__INTMAX_TYPE__", "long int");
    macros.define("__UINTMAX_TYPE__", "long unsigned int");
    macros.define("__INTPTR_TYPE__", "long int");
    macros.define("__UINTPTR_TYPE__", "long unsigned int");
    macros.define("__SIG_ATOMIC_TYPE__", "int");

    // Fixed-width type names
    macros.define("__INT8_TYPE__", "signed char");
    macros.define("__INT16_TYPE__", "short int");
    macros.define("__INT32_TYPE__", "int");
    macros.define("__INT64_TYPE__", "long int");
    macros.define("__UINT8_TYPE__", "unsigned char");
    macros.define("__UINT16_TYPE__", "short unsigned int");
    macros.define("__UINT32_TYPE__", "unsigned int");
    macros.define("__UINT64_TYPE__", "long unsigned int");

    // Integer type for char16_t and char32_t
    macros.define("__CHAR16_TYPE__", "short unsigned int");
    macros.define("__CHAR32_TYPE__", "unsigned int");
}

/// Define type name macros for 32-bit targets.
fn define_type_name_macros_32bit(macros: &mut MacroTable) {
    macros.define("__SIZE_TYPE__", "unsigned int");
    macros.define("__PTRDIFF_TYPE__", "int");
    macros.define("__WCHAR_TYPE__", "int"); // Usually still 32-bit
    macros.define("__WINT_TYPE__", "unsigned int");
    macros.define("__INTMAX_TYPE__", "long long int");
    macros.define("__UINTMAX_TYPE__", "long long unsigned int");
    macros.define("__INTPTR_TYPE__", "int");
    macros.define("__UINTPTR_TYPE__", "unsigned int");

    // 64-bit types use long long on 32-bit
    macros.define("__INT64_TYPE__", "long long int");
    macros.define("__UINT64_TYPE__", "long long unsigned int");
}

/// Define floating-point characteristics.
fn define_float_characteristics(macros: &mut MacroTable) {
    // Float
    macros.define("__FLT_RADIX__", "2");
    macros.define("__FLT_MANT_DIG__", "24");
    macros.define("__FLT_DIG__", "6");
    macros.define("__FLT_MIN_EXP__", "(-125)");
    macros.define("__FLT_MIN_10_EXP__", "(-37)");
    macros.define("__FLT_MAX_EXP__", "128");
    macros.define("__FLT_MAX_10_EXP__", "38");
    macros.define("__FLT_DECIMAL_DIG__", "9");
    macros.define("__FLT_MAX__", "3.40282346638528859812e+38F");
    macros.define("__FLT_MIN__", "1.17549435082228750797e-38F");
    macros.define("__FLT_EPSILON__", "1.19209289550781250000e-7F");
    macros.define("__FLT_DENORM_MIN__", "1.40129846432481707092e-45F");
    macros.define("__FLT_HAS_DENORM__", "1");
    macros.define("__FLT_HAS_INFINITY__", "1");
    macros.define("__FLT_HAS_QUIET_NAN__", "1");
    macros.define("__FLT_IS_IEC_60559__", "2");

    // Double
    macros.define("__DBL_MANT_DIG__", "53");
    macros.define("__DBL_DIG__", "15");
    macros.define("__DBL_MIN_EXP__", "(-1021)");
    macros.define("__DBL_MIN_10_EXP__", "(-307)");
    macros.define("__DBL_MAX_EXP__", "1024");
    macros.define("__DBL_MAX_10_EXP__", "308");
    macros.define("__DBL_DECIMAL_DIG__", "17");
    macros.define("__DBL_MAX__", "1.79769313486231570815e+308");
    macros.define("__DBL_MIN__", "2.22507385850720138309e-308");
    macros.define("__DBL_EPSILON__", "2.22044604925031308085e-16");
    macros.define("__DBL_DENORM_MIN__", "4.94065645841246544177e-324");
    macros.define("__DBL_HAS_DENORM__", "1");
    macros.define("__DBL_HAS_INFINITY__", "1");
    macros.define("__DBL_HAS_QUIET_NAN__", "1");
    macros.define("__DBL_IS_IEC_60559__", "2");

    // Long double (x87 80-bit)
    macros.define("__LDBL_MANT_DIG__", "64");
    macros.define("__LDBL_DIG__", "18");
    macros.define("__LDBL_MIN_EXP__", "(-16381)");
    macros.define("__LDBL_MIN_10_EXP__", "(-4931)");
    macros.define("__LDBL_MAX_EXP__", "16384");
    macros.define("__LDBL_MAX_10_EXP__", "4932");
    macros.define("__LDBL_DECIMAL_DIG__", "21");
    macros.define("__LDBL_MAX__", "1.18973149535723176502e+4932L");
    macros.define("__LDBL_MIN__", "3.36210314311209350626e-4932L");
    macros.define("__LDBL_EPSILON__", "1.08420217248550443401e-19L");
    macros.define("__LDBL_DENORM_MIN__", "3.64519953188247460253e-4951L");
    macros.define("__LDBL_HAS_DENORM__", "1");
    macros.define("__LDBL_HAS_INFINITY__", "1");
    macros.define("__LDBL_HAS_QUIET_NAN__", "1");
    macros.define("__LDBL_IS_IEC_60559__", "2");

    // Decimal dig
    macros.define("__DECIMAL_DIG__", "21");
}

/// Define atomic lock-free macros.
fn define_atomic_macros(macros: &mut MacroTable) {
    // All basic types are lock-free on modern x86_64
    macros.define("__GCC_ATOMIC_BOOL_LOCK_FREE", "2");
    macros.define("__GCC_ATOMIC_CHAR_LOCK_FREE", "2");
    macros.define("__GCC_ATOMIC_CHAR16_T_LOCK_FREE", "2");
    macros.define("__GCC_ATOMIC_CHAR32_T_LOCK_FREE", "2");
    macros.define("__GCC_ATOMIC_WCHAR_T_LOCK_FREE", "2");
    macros.define("__GCC_ATOMIC_SHORT_LOCK_FREE", "2");
    macros.define("__GCC_ATOMIC_INT_LOCK_FREE", "2");
    macros.define("__GCC_ATOMIC_LONG_LOCK_FREE", "2");
    macros.define("__GCC_ATOMIC_LLONG_LOCK_FREE", "2");
    macros.define("__GCC_ATOMIC_POINTER_LOCK_FREE", "2");
    macros.define("__ATOMIC_HLE_ACQUIRE", "65536");
    macros.define("__ATOMIC_HLE_RELEASE", "131072");
}

/// Clear architecture-specific macros.
fn clear_arch_macros(macros: &mut MacroTable) {
    // x86_64
    macros.undefine("__x86_64__");
    macros.undefine("__x86_64");
    macros.undefine("__amd64__");
    macros.undefine("__amd64");
    macros.undefine("__k8__");
    macros.undefine("__SSE__");
    macros.undefine("__SSE2__");
    macros.undefine("__SSE_MATH__");
    macros.undefine("__SSE2_MATH__");
    macros.undefine("__MMX__");
    macros.undefine("__SSE3__");
    macros.undefine("__SSSE3__");
    macros.undefine("__SSE4_1__");
    macros.undefine("__SSE4_2__");
    macros.undefine("__AVX__");
    macros.undefine("__AVX2__");
    macros.undefine("__code_model_small__");

    // aarch64
    macros.undefine("__aarch64__");
    macros.undefine("__arm64__");
    macros.undefine("__ARM_64BIT_STATE");
    macros.undefine("__ARM_ARCH");
    macros.undefine("__ARM_ARCH_8A");
    macros.undefine("__ARM_ARCH_ISA_A64");
    macros.undefine("__ARM_ARCH_PROFILE");
    macros.undefine("__ARM_NEON");
    macros.undefine("__ARM_NEON__");
    macros.undefine("__ARM_FEATURE_UNALIGNED");
    macros.undefine("__ARM_FEATURE_FMA");
    macros.undefine("__ARM_FP");
    macros.undefine("__ARM_PCS_AAPCS64");
    macros.undefine("__ARM_SIZEOF_WCHAR_T");
    macros.undefine("__ARM_SIZEOF_MINIMAL_ENUM");
    macros.undefine("__ARM_FEATURE_IDIV");
    macros.undefine("__ARM_FEATURE_CLZ");
    macros.undefine("__ARM_FEATURE_NUMERIC_MAXMIN");

    // riscv64
    macros.undefine("__riscv");
    macros.undefine("__riscv__");
    macros.undefine("__riscv_xlen");
    macros.undefine("__riscv_float_abi_double");
    macros.undefine("__riscv_float_abi_single");
    macros.undefine("__riscv_float_abi_soft");
    macros.undefine("__riscv_flen");
    macros.undefine("__riscv_div");
    macros.undefine("__riscv_mul");
    macros.undefine("__riscv_muldiv");
    macros.undefine("__riscv_fdiv");
    macros.undefine("__riscv_fsqrt");
    macros.undefine("__riscv_atomic");
    macros.undefine("__riscv_a");
    macros.undefine("__riscv_c");
    macros.undefine("__riscv_compressed");
    macros.undefine("__riscv_d");
    macros.undefine("__riscv_f");
    macros.undefine("__riscv_i");
    macros.undefine("__riscv_m");
    macros.undefine("__riscv_zicsr");
    macros.undefine("__riscv_zifencei");

    // i686
    macros.undefine("__i386__");
    macros.undefine("__i386");
    macros.undefine("i386");
    macros.undefine("__i686__");
    macros.undefine("__i686");
    macros.undefine("__ILP32__");
    macros.undefine("_ILP32");

    // LP64
    macros.undefine("__LP64__");
    macros.undefine("_LP64");
}

// pf:ensures:predefined_macros.set_target.arch_macros defines arch-specific macros
// pf:never:predefined_macros.set_target.never_leave_stale clears old arch macros
/// Switch to a different target architecture.
///
/// Valid targets: "x86_64", "aarch64", "riscv64", "i686", "i386"
pub fn set_target(macros: &mut MacroTable, target: &str) {
    // Clear existing architecture macros
    clear_arch_macros(macros);

    // Define new architecture macros
    match target {
        "x86_64" | "x86-64" | "amd64" => {
            macros.define("__LP64__", "1");
            macros.define("_LP64", "1");
            define_x86_64_macros(macros);
            define_sizeof_macros(macros);
            define_type_limit_macros(macros);
            define_type_name_macros(macros);
        }
        "aarch64" | "arm64" => {
            macros.define("__LP64__", "1");
            macros.define("_LP64", "1");
            define_aarch64_macros(macros);
            define_sizeof_macros(macros);
            define_type_limit_macros(macros);
            define_type_name_macros(macros);
        }
        "riscv64" => {
            macros.define("__LP64__", "1");
            macros.define("_LP64", "1");
            define_riscv64_macros(macros);
            define_sizeof_macros(macros);
            define_type_limit_macros(macros);
            define_type_name_macros(macros);
        }
        "i686" | "i386" | "x86" => {
            // 32-bit target
            define_i686_macros(macros);
            define_sizeof_macros_32bit(macros);
            define_type_limit_macros_32bit(macros);
            define_type_name_macros_32bit(macros);
        }
        _ => {
            // Unknown target, default to x86_64
            macros.define("__LP64__", "1");
            macros.define("_LP64", "1");
            define_x86_64_macros(macros);
        }
    }
}

/// Set __PIC__ / __pic__ macros.
pub fn set_pic(macros: &mut MacroTable, enabled: bool) {
    if enabled {
        macros.define("__PIC__", "2");
        macros.define("__pic__", "2");
        macros.define("__PIE__", "2");
        macros.define("__pie__", "2");
    } else {
        macros.undefine("__PIC__");
        macros.undefine("__pic__");
        macros.undefine("__PIE__");
        macros.undefine("__pie__");
    }
}

/// Set optimization macros.
pub fn set_optimize(macros: &mut MacroTable, optimize: bool, size: bool) {
    if optimize {
        macros.define("__OPTIMIZE__", "1");
    } else {
        macros.undefine("__OPTIMIZE__");
    }

    if size {
        macros.define("__OPTIMIZE_SIZE__", "1");
    } else {
        macros.undefine("__OPTIMIZE_SIZE__");
    }
}

/// Toggle GNU89 vs C99 inline semantics.
pub fn set_gnu89_inline(macros: &mut MacroTable, gnu89: bool) {
    if gnu89 {
        macros.define("__GNUC_GNU_INLINE__", "1");
        macros.undefine("__GNUC_STDC_INLINE__");
    } else {
        macros.define("__GNUC_STDC_INLINE__", "1");
        macros.undefine("__GNUC_GNU_INLINE__");
    }
}

/// Control SSE/SSE2/MMX macros.
pub fn set_sse_macros(macros: &mut MacroTable, no_sse: bool) {
    if no_sse {
        macros.undefine("__SSE__");
        macros.undefine("__SSE2__");
        macros.undefine("__SSE_MATH__");
        macros.undefine("__SSE2_MATH__");
        macros.undefine("__MMX__");
    } else {
        macros.define("__SSE__", "1");
        macros.define("__SSE2__", "1");
        macros.define("__SSE_MATH__", "1");
        macros.define("__SSE2_MATH__", "1");
        macros.define("__MMX__", "1");
    }
}

/// Control extended SIMD macros (SSE3, SSSE3, SSE4.x, AVX, AVX2).
pub fn set_extended_simd_macros(
    macros: &mut MacroTable,
    sse3: bool,
    ssse3: bool,
    sse4_1: bool,
    sse4_2: bool,
    avx: bool,
    avx2: bool,
) {
    if sse3 {
        macros.define("__SSE3__", "1");
    } else {
        macros.undefine("__SSE3__");
    }
    if ssse3 {
        macros.define("__SSSE3__", "1");
    } else {
        macros.undefine("__SSSE3__");
    }
    if sse4_1 {
        macros.define("__SSE4_1__", "1");
    } else {
        macros.undefine("__SSE4_1__");
    }
    if sse4_2 {
        macros.define("__SSE4_2__", "1");
    } else {
        macros.undefine("__SSE4_2__");
    }
    if avx {
        macros.define("__AVX__", "1");
    } else {
        macros.undefine("__AVX__");
    }
    if avx2 {
        macros.define("__AVX2__", "1");
    } else {
        macros.undefine("__AVX2__");
    }
}

/// Set RISC-V float ABI macros.
pub fn set_riscv_abi(macros: &mut MacroTable, abi: &str) {
    // Clear existing float ABI macros
    macros.undefine("__riscv_float_abi_double");
    macros.undefine("__riscv_float_abi_single");
    macros.undefine("__riscv_float_abi_soft");
    macros.undefine("__riscv_flen");

    match abi {
        "lp64d" => {
            macros.define("__riscv_float_abi_double", "1");
            macros.define("__riscv_flen", "64");
        }
        "lp64f" => {
            macros.define("__riscv_float_abi_single", "1");
            macros.define("__riscv_flen", "32");
        }
        "lp64" => {
            macros.define("__riscv_float_abi_soft", "1");
        }
        _ => {
            // Default to double
            macros.define("__riscv_float_abi_double", "1");
            macros.define("__riscv_flen", "64");
        }
    }
}

/// Set RISC-V march macros based on -march= flag.
pub fn set_riscv_march(macros: &mut MacroTable, march: &str) {
    // Parse march string (e.g., "rv64gc", "rv64imafdc")
    let has_f = march.contains('f') || march.contains('g');
    let has_d = march.contains('d') || march.contains('g');
    let has_c = march.contains('c') || march.contains('g');
    let has_a = march.contains('a') || march.contains('g');

    // Update extension macros
    if has_f {
        macros.define("__riscv_f", "1");
    } else {
        macros.undefine("__riscv_f");
    }
    if has_d {
        macros.define("__riscv_d", "1");
    } else {
        macros.undefine("__riscv_d");
    }
    if has_c {
        macros.define("__riscv_c", "1");
        macros.define("__riscv_compressed", "1");
    } else {
        macros.undefine("__riscv_c");
        macros.undefine("__riscv_compressed");
    }
    if has_a {
        macros.define("__riscv_a", "1");
        macros.define("__riscv_atomic", "1");
    } else {
        macros.undefine("__riscv_a");
        macros.undefine("__riscv_atomic");
    }
}

/// Set __STRICT_ANSI__ for -std=cXX non-GNU modes.
pub fn set_strict_ansi(macros: &mut MacroTable, strict: bool) {
    if strict {
        macros.define("__STRICT_ANSI__", "1");
    } else {
        macros.undefine("__STRICT_ANSI__");
    }
}

/// Get the bundled include directory path.
pub fn bundled_include_dir() -> Option<PathBuf> {
    // Try to find bundled headers relative to the executable
    if let Ok(exe_path) = std::env::current_exe() {
        let parent = exe_path.parent()?;

        // Try various relative paths
        let candidates = [
            parent.join("include"),
            parent.join("../include"),
            parent.join("../lib/ccc/include"),
            parent.join("../share/ccc/include"),
        ];

        for candidate in &candidates {
            if candidate.exists() {
                return Some(candidate.clone());
            }
        }
    }

    None
}

/// Get default system include paths.
pub fn default_system_include_paths() -> Vec<PathBuf> {
    let mut paths = Vec::new();

    // Bundled headers first (if they exist)
    if let Some(bundled) = bundled_include_dir() {
        paths.push(bundled);
    }

    // Standard Linux include paths
    let standard_paths = [
        "/usr/local/include",
        "/usr/include/x86_64-linux-gnu",
        "/usr/include",
    ];

    for path in &standard_paths {
        let p = PathBuf::from(path);
        if p.exists() {
            paths.push(p);
        }
    }

    // GCC internal headers (for stddef.h, etc.)
    let gcc_paths = [
        "/usr/lib/gcc/x86_64-linux-gnu/14/include",
        "/usr/lib/gcc/x86_64-linux-gnu/13/include",
        "/usr/lib/gcc/x86_64-linux-gnu/12/include",
        "/usr/lib/gcc/x86_64-linux-gnu/11/include",
        "/usr/lib/gcc/x86_64-linux-gnu/10/include",
        "/usr/lib/gcc/x86_64-linux-gnu/9/include",
    ];

    for path in &gcc_paths {
        let p = PathBuf::from(path);
        if p.exists() {
            paths.push(p);
            break; // Only use the first found GCC version
        }
    }

    paths
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_define_predefined_macros() {
        let mut macros = MacroTable::new();
        define_predefined_macros(&mut macros);

        assert!(macros.is_defined("__STDC__"));
        assert!(macros.is_defined("__GNUC__"));
        assert!(macros.is_defined("__x86_64__"));
        assert!(macros.is_defined("__linux__"));
    }

    #[test]
    fn test_set_target_x86_64() {
        let mut macros = MacroTable::new();
        define_predefined_macros(&mut macros);
        set_target(&mut macros, "x86_64");

        assert!(macros.is_defined("__x86_64__"));
        assert!(macros.is_defined("__LP64__"));
        assert!(!macros.is_defined("__aarch64__"));
    }

    #[test]
    fn test_set_target_aarch64() {
        let mut macros = MacroTable::new();
        define_predefined_macros(&mut macros);
        set_target(&mut macros, "aarch64");

        assert!(macros.is_defined("__aarch64__"));
        assert!(macros.is_defined("__ARM_NEON"));
        assert!(macros.is_defined("__LP64__"));
        assert!(!macros.is_defined("__x86_64__"));
    }

    #[test]
    fn test_set_target_riscv64() {
        let mut macros = MacroTable::new();
        define_predefined_macros(&mut macros);
        set_target(&mut macros, "riscv64");

        assert!(macros.is_defined("__riscv"));
        assert!(macros.is_defined("__riscv_xlen"));
        assert!(!macros.is_defined("__x86_64__"));
    }

    #[test]
    fn test_set_target_i686() {
        let mut macros = MacroTable::new();
        define_predefined_macros(&mut macros);
        set_target(&mut macros, "i686");

        assert!(macros.is_defined("__i386__"));
        assert!(macros.is_defined("__i686__"));
        assert!(!macros.is_defined("__LP64__"));
        assert!(!macros.is_defined("__x86_64__"));
    }

    #[test]
    fn test_set_pic() {
        let mut macros = MacroTable::new();

        set_pic(&mut macros, true);
        assert!(macros.is_defined("__PIC__"));
        assert!(macros.is_defined("__PIE__"));

        set_pic(&mut macros, false);
        assert!(!macros.is_defined("__PIC__"));
        assert!(!macros.is_defined("__PIE__"));
    }

    #[test]
    fn test_gcc_compat_macros() {
        let mut macros = MacroTable::new();
        define_predefined_macros(&mut macros);

        let gnuc = macros.get("__GNUC__").unwrap();
        assert_eq!(gnuc.body, "14");

        let gnuc_minor = macros.get("__GNUC_MINOR__").unwrap();
        assert_eq!(gnuc_minor.body, "2");
    }
}
