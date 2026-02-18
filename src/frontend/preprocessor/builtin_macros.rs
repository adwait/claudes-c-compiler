//! Builtin macro definitions for standard headers.
//!
//! This module provides macro definitions that substitute for standard headers
//! (`<limits.h>`, `<stdint.h>`, `<stddef.h>`, `<float.h>`, `<inttypes.h>`)
//! when they are not available on the system.

use super::macro_defs::MacroTable;

/// Define `<limits.h>` macros.
pub fn define_limits_macros(macros: &mut MacroTable) {
    // Character limits
    macros.define("CHAR_BIT", "8");
    macros.define("SCHAR_MIN", "(-128)");
    macros.define("SCHAR_MAX", "127");
    macros.define("UCHAR_MAX", "255");
    macros.define("CHAR_MIN", "(-128)");
    macros.define("CHAR_MAX", "127");

    // Short limits
    macros.define("SHRT_MIN", "(-32768)");
    macros.define("SHRT_MAX", "32767");
    macros.define("USHRT_MAX", "65535");

    // Int limits
    macros.define("INT_MIN", "(-2147483647-1)");
    macros.define("INT_MAX", "2147483647");
    macros.define("UINT_MAX", "4294967295U");

    // Long limits (LP64)
    macros.define("LONG_MIN", "(-9223372036854775807L-1L)");
    macros.define("LONG_MAX", "9223372036854775807L");
    macros.define("ULONG_MAX", "18446744073709551615UL");

    // Long long limits
    macros.define("LLONG_MIN", "(-9223372036854775807LL-1LL)");
    macros.define("LLONG_MAX", "9223372036854775807LL");
    macros.define("ULLONG_MAX", "18446744073709551615ULL");

    // POSIX additions
    macros.define("SSIZE_MAX", "9223372036854775807L");
    macros.define("MB_LEN_MAX", "16");
}

/// Define `<stdint.h>` macros.
pub fn define_stdint_macros(macros: &mut MacroTable) {
    // Exact-width integer type limits
    macros.define("INT8_MIN", "(-128)");
    macros.define("INT8_MAX", "127");
    macros.define("UINT8_MAX", "255");

    macros.define("INT16_MIN", "(-32768)");
    macros.define("INT16_MAX", "32767");
    macros.define("UINT16_MAX", "65535");

    macros.define("INT32_MIN", "(-2147483647-1)");
    macros.define("INT32_MAX", "2147483647");
    macros.define("UINT32_MAX", "4294967295U");

    macros.define("INT64_MIN", "(-9223372036854775807LL-1LL)");
    macros.define("INT64_MAX", "9223372036854775807LL");
    macros.define("UINT64_MAX", "18446744073709551615ULL");

    // Minimum-width integer type limits
    macros.define("INT_LEAST8_MIN", "(-128)");
    macros.define("INT_LEAST8_MAX", "127");
    macros.define("UINT_LEAST8_MAX", "255");

    macros.define("INT_LEAST16_MIN", "(-32768)");
    macros.define("INT_LEAST16_MAX", "32767");
    macros.define("UINT_LEAST16_MAX", "65535");

    macros.define("INT_LEAST32_MIN", "(-2147483647-1)");
    macros.define("INT_LEAST32_MAX", "2147483647");
    macros.define("UINT_LEAST32_MAX", "4294967295U");

    macros.define("INT_LEAST64_MIN", "(-9223372036854775807LL-1LL)");
    macros.define("INT_LEAST64_MAX", "9223372036854775807LL");
    macros.define("UINT_LEAST64_MAX", "18446744073709551615ULL");

    // Fastest minimum-width integer type limits
    macros.define("INT_FAST8_MIN", "(-128)");
    macros.define("INT_FAST8_MAX", "127");
    macros.define("UINT_FAST8_MAX", "255");

    macros.define("INT_FAST16_MIN", "(-9223372036854775807L-1L)");
    macros.define("INT_FAST16_MAX", "9223372036854775807L");
    macros.define("UINT_FAST16_MAX", "18446744073709551615UL");

    macros.define("INT_FAST32_MIN", "(-9223372036854775807L-1L)");
    macros.define("INT_FAST32_MAX", "9223372036854775807L");
    macros.define("UINT_FAST32_MAX", "18446744073709551615UL");

    macros.define("INT_FAST64_MIN", "(-9223372036854775807L-1L)");
    macros.define("INT_FAST64_MAX", "9223372036854775807L");
    macros.define("UINT_FAST64_MAX", "18446744073709551615UL");

    // Pointer integer type limits (LP64)
    macros.define("INTPTR_MIN", "(-9223372036854775807L-1L)");
    macros.define("INTPTR_MAX", "9223372036854775807L");
    macros.define("UINTPTR_MAX", "18446744073709551615UL");

    // Greatest-width integer type limits
    macros.define("INTMAX_MIN", "(-9223372036854775807LL-1LL)");
    macros.define("INTMAX_MAX", "9223372036854775807LL");
    macros.define("UINTMAX_MAX", "18446744073709551615ULL");

    // Other limits
    macros.define("PTRDIFF_MIN", "(-9223372036854775807L-1L)");
    macros.define("PTRDIFF_MAX", "9223372036854775807L");
    macros.define("SIZE_MAX", "18446744073709551615UL");
    macros.define("SIG_ATOMIC_MIN", "(-2147483647-1)");
    macros.define("SIG_ATOMIC_MAX", "2147483647");
    macros.define("WCHAR_MIN", "(-2147483647-1)");
    macros.define("WCHAR_MAX", "2147483647");
    macros.define("WINT_MIN", "0U");
    macros.define("WINT_MAX", "4294967295U");

    // Integer constant macros (function-like macros using ## for suffix pasting)
    macros.define_function("INT8_C", vec!["c".to_string()], "c", false);
    macros.define_function("INT16_C", vec!["c".to_string()], "c", false);
    macros.define_function("INT32_C", vec!["c".to_string()], "c", false);
    macros.define_function("INT64_C", vec!["c".to_string()], "c ## LL", false);
    macros.define_function("INTMAX_C", vec!["c".to_string()], "c ## LL", false);

    macros.define_function("UINT8_C", vec!["c".to_string()], "c", false);
    macros.define_function("UINT16_C", vec!["c".to_string()], "c", false);
    macros.define_function("UINT32_C", vec!["c".to_string()], "c ## U", false);
    macros.define_function("UINT64_C", vec!["c".to_string()], "c ## ULL", false);
    macros.define_function("UINTMAX_C", vec!["c".to_string()], "c ## ULL", false);
}

/// Define `<stddef.h>` macros.
pub fn define_stddef_macros(macros: &mut MacroTable) {
    macros.define("NULL", "((void*)0)");
    // offsetof is implemented as a builtin, but we provide a macro definition too
    macros.define_function(
        "offsetof",
        vec!["type".to_string(), "member".to_string()],
        "__builtin_offsetof(type, member)",
        false,
    );
}

/// Define `<stdbool.h>` macros.
pub fn define_stdbool_macros(macros: &mut MacroTable) {
    macros.define("bool", "_Bool");
    macros.define("true", "1");
    macros.define("false", "0");
    macros.define("__bool_true_false_are_defined", "1");
}

/// Define `<stdatomic.h>` macros.
pub fn define_stdatomic_macros(macros: &mut MacroTable) {
    // Memory order constants
    macros.define("__ATOMIC_RELAXED", "0");
    macros.define("__ATOMIC_CONSUME", "1");
    macros.define("__ATOMIC_ACQUIRE", "2");
    macros.define("__ATOMIC_RELEASE", "3");
    macros.define("__ATOMIC_ACQ_REL", "4");
    macros.define("__ATOMIC_SEQ_CST", "5");

    // C11 memory_order enum values
    macros.define("memory_order_relaxed", "0");
    macros.define("memory_order_consume", "1");
    macros.define("memory_order_acquire", "2");
    macros.define("memory_order_release", "3");
    macros.define("memory_order_acq_rel", "4");
    macros.define("memory_order_seq_cst", "5");

    // Lock-free macros (2 = always lock-free)
    macros.define("ATOMIC_BOOL_LOCK_FREE", "2");
    macros.define("ATOMIC_CHAR_LOCK_FREE", "2");
    macros.define("ATOMIC_CHAR16_T_LOCK_FREE", "2");
    macros.define("ATOMIC_CHAR32_T_LOCK_FREE", "2");
    macros.define("ATOMIC_WCHAR_T_LOCK_FREE", "2");
    macros.define("ATOMIC_SHORT_LOCK_FREE", "2");
    macros.define("ATOMIC_INT_LOCK_FREE", "2");
    macros.define("ATOMIC_LONG_LOCK_FREE", "2");
    macros.define("ATOMIC_LLONG_LOCK_FREE", "2");
    macros.define("ATOMIC_POINTER_LOCK_FREE", "2");
}

/// Define `<float.h>` macros.
pub fn define_float_macros(macros: &mut MacroTable) {
    // Float (32-bit IEEE 754)
    macros.define("FLT_RADIX", "2");
    macros.define("FLT_MANT_DIG", "24");
    macros.define("FLT_DIG", "6");
    macros.define("FLT_MIN_EXP", "(-125)");
    macros.define("FLT_MIN_10_EXP", "(-37)");
    macros.define("FLT_MAX_EXP", "128");
    macros.define("FLT_MAX_10_EXP", "38");
    macros.define("FLT_MAX", "3.40282346638528859812e+38F");
    macros.define("FLT_EPSILON", "1.19209289550781250000e-7F");
    macros.define("FLT_MIN", "1.17549435082228750797e-38F");
    macros.define("FLT_TRUE_MIN", "1.40129846432481707092e-45F");
    macros.define("FLT_DECIMAL_DIG", "9");
    macros.define("FLT_HAS_SUBNORM", "1");

    // Double (64-bit IEEE 754)
    macros.define("DBL_MANT_DIG", "53");
    macros.define("DBL_DIG", "15");
    macros.define("DBL_MIN_EXP", "(-1021)");
    macros.define("DBL_MIN_10_EXP", "(-307)");
    macros.define("DBL_MAX_EXP", "1024");
    macros.define("DBL_MAX_10_EXP", "308");
    macros.define("DBL_MAX", "1.79769313486231570815e+308");
    macros.define("DBL_EPSILON", "2.22044604925031308085e-16");
    macros.define("DBL_MIN", "2.22507385850720138309e-308");
    macros.define("DBL_TRUE_MIN", "4.94065645841246544177e-324");
    macros.define("DBL_DECIMAL_DIG", "17");
    macros.define("DBL_HAS_SUBNORM", "1");

    // Long double (80-bit x87 extended precision on x86_64)
    macros.define("LDBL_MANT_DIG", "64");
    macros.define("LDBL_DIG", "18");
    macros.define("LDBL_MIN_EXP", "(-16381)");
    macros.define("LDBL_MIN_10_EXP", "(-4931)");
    macros.define("LDBL_MAX_EXP", "16384");
    macros.define("LDBL_MAX_10_EXP", "4932");
    macros.define("LDBL_MAX", "1.18973149535723176502e+4932L");
    macros.define("LDBL_EPSILON", "1.08420217248550443401e-19L");
    macros.define("LDBL_MIN", "3.36210314311209350626e-4932L");
    macros.define("LDBL_TRUE_MIN", "3.64519953188247460253e-4951L");
    macros.define("LDBL_DECIMAL_DIG", "21");
    macros.define("LDBL_HAS_SUBNORM", "1");

    // General
    macros.define("DECIMAL_DIG", "21");
    macros.define("FLT_ROUNDS", "1"); // Round to nearest
    macros.define("FLT_EVAL_METHOD", "0"); // Evaluate in native precision
}

/// Define `<inttypes.h>` format macros.
pub fn define_inttypes_macros(macros: &mut MacroTable) {
    // printf format macros for signed integers
    macros.define("PRId8", "\"d\"");
    macros.define("PRId16", "\"d\"");
    macros.define("PRId32", "\"d\"");
    macros.define("PRId64", "\"ld\"");
    macros.define("PRIdLEAST8", "\"d\"");
    macros.define("PRIdLEAST16", "\"d\"");
    macros.define("PRIdLEAST32", "\"d\"");
    macros.define("PRIdLEAST64", "\"ld\"");
    macros.define("PRIdFAST8", "\"d\"");
    macros.define("PRIdFAST16", "\"ld\"");
    macros.define("PRIdFAST32", "\"ld\"");
    macros.define("PRIdFAST64", "\"ld\"");
    macros.define("PRIdMAX", "\"ld\"");
    macros.define("PRIdPTR", "\"ld\"");

    macros.define("PRIi8", "\"i\"");
    macros.define("PRIi16", "\"i\"");
    macros.define("PRIi32", "\"i\"");
    macros.define("PRIi64", "\"li\"");
    macros.define("PRIiLEAST8", "\"i\"");
    macros.define("PRIiLEAST16", "\"i\"");
    macros.define("PRIiLEAST32", "\"i\"");
    macros.define("PRIiLEAST64", "\"li\"");
    macros.define("PRIiFAST8", "\"i\"");
    macros.define("PRIiFAST16", "\"li\"");
    macros.define("PRIiFAST32", "\"li\"");
    macros.define("PRIiFAST64", "\"li\"");
    macros.define("PRIiMAX", "\"li\"");
    macros.define("PRIiPTR", "\"li\"");

    // printf format macros for unsigned integers (decimal)
    macros.define("PRIu8", "\"u\"");
    macros.define("PRIu16", "\"u\"");
    macros.define("PRIu32", "\"u\"");
    macros.define("PRIu64", "\"lu\"");
    macros.define("PRIuLEAST8", "\"u\"");
    macros.define("PRIuLEAST16", "\"u\"");
    macros.define("PRIuLEAST32", "\"u\"");
    macros.define("PRIuLEAST64", "\"lu\"");
    macros.define("PRIuFAST8", "\"u\"");
    macros.define("PRIuFAST16", "\"lu\"");
    macros.define("PRIuFAST32", "\"lu\"");
    macros.define("PRIuFAST64", "\"lu\"");
    macros.define("PRIuMAX", "\"lu\"");
    macros.define("PRIuPTR", "\"lu\"");

    // printf format macros for unsigned integers (octal)
    macros.define("PRIo8", "\"o\"");
    macros.define("PRIo16", "\"o\"");
    macros.define("PRIo32", "\"o\"");
    macros.define("PRIo64", "\"lo\"");
    macros.define("PRIoLEAST8", "\"o\"");
    macros.define("PRIoLEAST16", "\"o\"");
    macros.define("PRIoLEAST32", "\"o\"");
    macros.define("PRIoLEAST64", "\"lo\"");
    macros.define("PRIoFAST8", "\"o\"");
    macros.define("PRIoFAST16", "\"lo\"");
    macros.define("PRIoFAST32", "\"lo\"");
    macros.define("PRIoFAST64", "\"lo\"");
    macros.define("PRIoMAX", "\"lo\"");
    macros.define("PRIoPTR", "\"lo\"");

    // printf format macros for unsigned integers (lowercase hex)
    macros.define("PRIx8", "\"x\"");
    macros.define("PRIx16", "\"x\"");
    macros.define("PRIx32", "\"x\"");
    macros.define("PRIx64", "\"lx\"");
    macros.define("PRIxLEAST8", "\"x\"");
    macros.define("PRIxLEAST16", "\"x\"");
    macros.define("PRIxLEAST32", "\"x\"");
    macros.define("PRIxLEAST64", "\"lx\"");
    macros.define("PRIxFAST8", "\"x\"");
    macros.define("PRIxFAST16", "\"lx\"");
    macros.define("PRIxFAST32", "\"lx\"");
    macros.define("PRIxFAST64", "\"lx\"");
    macros.define("PRIxMAX", "\"lx\"");
    macros.define("PRIxPTR", "\"lx\"");

    // printf format macros for unsigned integers (uppercase hex)
    macros.define("PRIX8", "\"X\"");
    macros.define("PRIX16", "\"X\"");
    macros.define("PRIX32", "\"X\"");
    macros.define("PRIX64", "\"lX\"");
    macros.define("PRIXLEAST8", "\"X\"");
    macros.define("PRIXLEAST16", "\"X\"");
    macros.define("PRIXLEAST32", "\"X\"");
    macros.define("PRIXLEAST64", "\"lX\"");
    macros.define("PRIXFAST8", "\"X\"");
    macros.define("PRIXFAST16", "\"lX\"");
    macros.define("PRIXFAST32", "\"lX\"");
    macros.define("PRIXFAST64", "\"lX\"");
    macros.define("PRIXMAX", "\"lX\"");
    macros.define("PRIXPTR", "\"lX\"");

    // scanf format macros for signed integers
    macros.define("SCNd8", "\"hhd\"");
    macros.define("SCNd16", "\"hd\"");
    macros.define("SCNd32", "\"d\"");
    macros.define("SCNd64", "\"ld\"");
    macros.define("SCNdLEAST8", "\"hhd\"");
    macros.define("SCNdLEAST16", "\"hd\"");
    macros.define("SCNdLEAST32", "\"d\"");
    macros.define("SCNdLEAST64", "\"ld\"");
    macros.define("SCNdFAST8", "\"hhd\"");
    macros.define("SCNdFAST16", "\"ld\"");
    macros.define("SCNdFAST32", "\"ld\"");
    macros.define("SCNdFAST64", "\"ld\"");
    macros.define("SCNdMAX", "\"ld\"");
    macros.define("SCNdPTR", "\"ld\"");

    macros.define("SCNi8", "\"hhi\"");
    macros.define("SCNi16", "\"hi\"");
    macros.define("SCNi32", "\"i\"");
    macros.define("SCNi64", "\"li\"");
    macros.define("SCNiLEAST8", "\"hhi\"");
    macros.define("SCNiLEAST16", "\"hi\"");
    macros.define("SCNiLEAST32", "\"i\"");
    macros.define("SCNiLEAST64", "\"li\"");
    macros.define("SCNiFAST8", "\"hhi\"");
    macros.define("SCNiFAST16", "\"li\"");
    macros.define("SCNiFAST32", "\"li\"");
    macros.define("SCNiFAST64", "\"li\"");
    macros.define("SCNiMAX", "\"li\"");
    macros.define("SCNiPTR", "\"li\"");

    // scanf format macros for unsigned integers
    macros.define("SCNu8", "\"hhu\"");
    macros.define("SCNu16", "\"hu\"");
    macros.define("SCNu32", "\"u\"");
    macros.define("SCNu64", "\"lu\"");
    macros.define("SCNuLEAST8", "\"hhu\"");
    macros.define("SCNuLEAST16", "\"hu\"");
    macros.define("SCNuLEAST32", "\"u\"");
    macros.define("SCNuLEAST64", "\"lu\"");
    macros.define("SCNuFAST8", "\"hhu\"");
    macros.define("SCNuFAST16", "\"lu\"");
    macros.define("SCNuFAST32", "\"lu\"");
    macros.define("SCNuFAST64", "\"lu\"");
    macros.define("SCNuMAX", "\"lu\"");
    macros.define("SCNuPTR", "\"lu\"");

    // scanf format macros for hex
    macros.define("SCNx8", "\"hhx\"");
    macros.define("SCNx16", "\"hx\"");
    macros.define("SCNx32", "\"x\"");
    macros.define("SCNx64", "\"lx\"");
    macros.define("SCNxLEAST8", "\"hhx\"");
    macros.define("SCNxLEAST16", "\"hx\"");
    macros.define("SCNxLEAST32", "\"x\"");
    macros.define("SCNxLEAST64", "\"lx\"");
    macros.define("SCNxFAST8", "\"hhx\"");
    macros.define("SCNxFAST16", "\"lx\"");
    macros.define("SCNxFAST32", "\"lx\"");
    macros.define("SCNxFAST64", "\"lx\"");
    macros.define("SCNxMAX", "\"lx\"");
    macros.define("SCNxPTR", "\"lx\"");

    // scanf format macros for octal
    macros.define("SCNo8", "\"hho\"");
    macros.define("SCNo16", "\"ho\"");
    macros.define("SCNo32", "\"o\"");
    macros.define("SCNo64", "\"lo\"");
    macros.define("SCNoLEAST8", "\"hho\"");
    macros.define("SCNoLEAST16", "\"ho\"");
    macros.define("SCNoLEAST32", "\"o\"");
    macros.define("SCNoLEAST64", "\"lo\"");
    macros.define("SCNoFAST8", "\"hho\"");
    macros.define("SCNoFAST16", "\"lo\"");
    macros.define("SCNoFAST32", "\"lo\"");
    macros.define("SCNoFAST64", "\"lo\"");
    macros.define("SCNoMAX", "\"lo\"");
    macros.define("SCNoPTR", "\"lo\"");
}

/// Define type traits macros (GCC extensions and standard header helpers).
pub fn define_type_traits_macros(macros: &mut MacroTable) {
    // Type width macros (GCC extension)
    macros.define("__CHAR_WIDTH__", "8");
    macros.define("__SHRT_WIDTH__", "16");
    macros.define("__INT_WIDTH__", "32");
    macros.define("__LONG_WIDTH__", "64");
    macros.define("__LONG_LONG_WIDTH__", "64");
    macros.define("__PTRDIFF_WIDTH__", "64");
    macros.define("__SIZE_WIDTH__", "64");
    macros.define("__WCHAR_WIDTH__", "32");
    macros.define("__WINT_WIDTH__", "32");
    macros.define("__SIZEOF_WCHAR_T__", "4");
    macros.define("__SIZEOF_WINT_T__", "4");

    // Byte order
    macros.define("__BYTE_ORDER__", "__ORDER_LITTLE_ENDIAN__");
    macros.define("__ORDER_LITTLE_ENDIAN__", "1234");
    macros.define("__ORDER_BIG_ENDIAN__", "4321");
    macros.define("__ORDER_PDP_ENDIAN__", "3412");

    // C11/C17 feature test macros
    macros.define("__STDC_UTF_16__", "1");
    macros.define("__STDC_UTF_32__", "1");
    // These are not defined because we support them:
    // macros.define("__STDC_NO_ATOMICS__", "1");
    // macros.define("__STDC_NO_VLA__", "1");
}

/// Define common stdlib macros.
pub fn define_stdlib_macros(macros: &mut MacroTable) {
    macros.define("EXIT_SUCCESS", "0");
    macros.define("EXIT_FAILURE", "1");
    macros.define("RAND_MAX", "2147483647");
}

/// Define common stdio macros.
pub fn define_stdio_macros(macros: &mut MacroTable) {
    macros.define("EOF", "(-1)");
    macros.define("BUFSIZ", "8192");
    macros.define("SEEK_SET", "0");
    macros.define("SEEK_CUR", "1");
    macros.define("SEEK_END", "2");
    macros.define("FILENAME_MAX", "4096");
    macros.define("FOPEN_MAX", "16");
    macros.define("TMP_MAX", "238328");
    macros.define("L_tmpnam", "20");
}

/// Define common errno macros.
pub fn define_errno_macros(macros: &mut MacroTable) {
    macros.define("ENOENT", "2");
    macros.define("EINTR", "4");
    macros.define("EIO", "5");
    macros.define("ENOMEM", "12");
    macros.define("EACCES", "13");
    macros.define("EEXIST", "17");
    macros.define("ENOTDIR", "20");
    macros.define("EISDIR", "21");
    macros.define("EINVAL", "22");
    macros.define("ENFILE", "23");
    macros.define("EMFILE", "24");
    macros.define("ENOSPC", "28");
    macros.define("EPIPE", "32");
    macros.define("ERANGE", "34");
    macros.define("ENOSYS", "38");
    macros.define("EDOM", "33");
}

/// Define common signal macros.
pub fn define_signal_macros(macros: &mut MacroTable) {
    macros.define("SIGABRT", "6");
    macros.define("SIGFPE", "8");
    macros.define("SIGILL", "4");
    macros.define("SIGINT", "2");
    macros.define("SIGSEGV", "11");
    macros.define("SIGTERM", "15");
    macros.define("SIG_DFL", "((void(*)(int))0)");
    macros.define("SIG_IGN", "((void(*)(int))1)");
    macros.define("SIG_ERR", "((void(*)(int))-1)");
}

/// Define all builtin macros (called when preprocessor is initialized).
pub fn define_all_builtin_macros(macros: &mut MacroTable) {
    define_limits_macros(macros);
    define_stdint_macros(macros);
    define_stddef_macros(macros);
    define_stdatomic_macros(macros);
    define_float_macros(macros);
    define_inttypes_macros(macros);
    define_type_traits_macros(macros);
    define_stdlib_macros(macros);
    define_stdio_macros(macros);
    define_errno_macros(macros);
    define_signal_macros(macros);
}

/// Inject builtins for <stdarg.h> when included.
pub fn inject_stdarg_builtins(macros: &mut MacroTable) {
    macros.define_function(
        "va_start",
        vec!["ap".to_string(), "param".to_string()],
        "__builtin_va_start(ap, param)",
        false,
    );
    macros.define_function(
        "va_end",
        vec!["ap".to_string()],
        "__builtin_va_end(ap)",
        false,
    );
    macros.define_function(
        "va_arg",
        vec!["ap".to_string(), "type".to_string()],
        "__builtin_va_arg(ap, type)",
        false,
    );
    macros.define_function(
        "va_copy",
        vec!["dest".to_string(), "src".to_string()],
        "__builtin_va_copy(dest, src)",
        false,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_limits_macros() {
        let mut macros = MacroTable::new();
        define_limits_macros(&mut macros);

        assert!(macros.is_defined("INT_MAX"));
        assert!(macros.is_defined("LONG_MAX"));
        assert!(macros.is_defined("CHAR_BIT"));
    }

    #[test]
    fn test_stdint_macros() {
        let mut macros = MacroTable::new();
        define_stdint_macros(&mut macros);

        assert!(macros.is_defined("INT64_MAX"));
        assert!(macros.is_defined("SIZE_MAX"));
        assert!(macros.is_defined("INT64_C"));
    }

    #[test]
    fn test_float_macros() {
        let mut macros = MacroTable::new();
        define_float_macros(&mut macros);

        assert!(macros.is_defined("FLT_MAX"));
        assert!(macros.is_defined("DBL_EPSILON"));
        assert!(macros.is_defined("LDBL_MANT_DIG"));
    }

    #[test]
    fn test_inttypes_format_macros() {
        let mut macros = MacroTable::new();
        define_inttypes_macros(&mut macros);

        assert!(macros.is_defined("PRId64"));
        assert!(macros.is_defined("PRIx32"));
        assert!(macros.is_defined("SCNu16"));
    }

    #[test]
    fn test_stdarg_builtins() {
        let mut macros = MacroTable::new();
        inject_stdarg_builtins(&mut macros);

        let va_start = macros.get("va_start").unwrap();
        assert!(va_start.is_function_like);
        assert_eq!(va_start.params.len(), 2);
    }
}
