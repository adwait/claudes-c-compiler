//! Builtin function database for GCC `__builtin_*` and Intel `_mm_*` intrinsics.
//!
//! Provides a static map from builtin names to their lowering behavior, allowing
//! sema to recognize these names without emitting "implicit declaration" warnings.

use std::sync::LazyLock;
use crate::common::fx_hash::FxHashMap;

/// Lowering behavior for a builtin function.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BuiltinKind {
    /// Emit a call to the named libc function.
    /// Example: `__builtin_memcpy` -> call `memcpy`
    LibcAlias(&'static str),
    
    /// Return the first argument unchanged (identity function).
    /// Example: `__builtin_expect(x, 0)` -> `x`
    Identity,
    
    /// Evaluate to a compile-time floating-point constant.
    /// Example: `__builtin_nan("")` -> `NaN`
    ConstantF64(f64),
    
    /// Requires target-specific codegen (LLVM intrinsic or inline asm).
    /// Example: `__builtin_clz`, `_mm_set1_epi8`
    Intrinsic(BuiltinIntrinsic),
}

/// Target-specific intrinsic operations requiring special lowering.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuiltinIntrinsic {
    // Bit manipulation
    Clz, Ctz, Popcount, Ffs, Parity, Clrsb,
    Bswap, // Unified bswap (size determined at runtime)
    Bswap16, Bswap32, Bswap64,
    
    // Overflow arithmetic
    AddOverflow, SubOverflow, MulOverflow,
    SAddOverflow, SSubOverflow, SMulOverflow,
    UAddOverflow, USubOverflow, UMulOverflow,
    AddOverflowP, SubOverflowP, MulOverflowP,
    
    // Floating-point classification
    FpClassify, IsNan, IsInf, IsFinite, IsNormal, SignBit, IsInfSign,
    
    // Floating-point comparison (non-trapping)
    FpCompare, // Unified FP comparison
    Isgreater, Isgreaterequal, Isless, Islessequal, Islessgreater, Isunordered,
    
    // Atomics and fences
    Fence, // __sync_synchronize
    SyncSynchronize,
    
    // Complex numbers
    ComplexReal, ComplexImag, ComplexConj, ComplexConstruct,
    Creal, Cimag, Conj, Complex,
    
    // Variadic arguments
    VaStart, VaEnd, VaCopy,
    
    // Dynamic stack allocation
    Alloca, AllocaWithAlign,
    
    // Return/frame address
    ReturnAddress, FrameAddress,
    
    // Thread pointer (TLS base address)
    ThreadPointer,
    
    // Compile-time queries
    ConstantP, ObjectSize, ClassifyType,
    
    // Fortification wrappers (__*_chk functions)
    MemcpyChk, MemmoveChk, MemsetChk, StrcpyChk, StrncpyChk,
    SprintfChk, SnprintfChk, VsprintfChk, VsnprintfChk,
    
    // Variadic forwarding
    VaArgPack, VaArgPackLen,
    
    // CPU feature detection
    CpuInit, CpuSupports,
    
    // Prefetch (no-op)
    Prefetch,
    
    // x86 SSE/SSE2/SSE4.1/AES-NI/CLMUL intrinsics
    // (128-bit SIMD operations)
    MmSet1Epi8, MmSet1Epi16, MmSet1Epi32, MmSet1Epi64x,
    MmSetrEpi8, MmSetrEpi16, MmSetrEpi32, MmSetrEpi64x,
    MmSetzeroSi128,
    MmAdd, MmSub, MmMul, MmDiv,
    MmAnd, MmOr, MmXor, MmAndnot,
    MmSlli, MmSrli, MmSrai,
    MmPacks, MmPackus,
    MmUnpacklo, MmUnpackhi,
    MmShuffle,
    MmBlend, MmInsert, MmExtract,
    MmCmpEq, MmCmpGt, MmCmpLt,
    MmAesenc, MmAesenclast, MmAesdec, MmAesdeclast, MmAeskeygenassist,
    MmClmulqdq,
    
    // x86-specific intrinsics (additional)
    Nop, // No-op intrinsic
    FortifyChk, // Generic fortification check
    X86Pause, X86Sfence, X86Lfence, X86Mfence,
    X86Movnti, X86Movnti64, X86Movntdq, X86Movntpd,
    X86Storedqu, X86Storeldi128, X86Loaddqu, X86Loadldi128,
    X86Pmovmskb128,
    X86Pextrb128, X86Pextrd128, X86Pextrq128, X86Pextrw128,
    X86Pinsrb128, X86Pinsrd128, X86Pinsrq128, X86Pinsrw128,
    X86Cvtsi128Si32, X86Cvtsi128Si64, X86Cvtsi32Si128,
    X86Crc32_8, X86Crc32_16, X86Crc32_32, X86Crc32_64,
    X86Clflush,
    X86Pcmpeqb128, X86Pcmpeqd128, X86Pcmpgtb128, X86Pcmpgtw128,
    X86Psubusb128, X86Psubsb128, X86Psubw128, X86Psubd128,
    X86Por128, X86Pand128, X86Pxor128,
    X86Set1Epi8, X86Set1Epi16, X86Set1Epi32,
    X86Paddw128, X86Paddd128,
    X86Pmulhw128, X86Pmaddwd128,
    X86Packuswb128, X86Packsswb128, X86Packssdw128,
    X86Punpcklbw128, X86Punpcklwd128,
    X86Punpckhbw128, X86Punpckhwd128,
    X86Pshuflw128, X86Pshufhw128,
    X86Psllwi128, X86Pslldi128,
    X86Psrlwi128, X86Psrldi128,
    X86Psrawi128, X86Psradi128,
    X86Aesenc128, X86Aesenclast128, X86Aesdec128, X86Aesdeclast128,
    X86Aesimc128, X86Aeskeygenassist128,
    X86Pclmulqdq128,
    X86Pslldqi128, X86Psrldqi128, X86Psllqi128, X86Psrlqi128,
    X86Pshufd128,
}

/// Builtin function metadata.
#[derive(Debug, Clone, Copy)]
pub struct BuiltinInfo {
    pub kind: BuiltinKind,
}

/// Static database mapping builtin names to their lowering behavior.
static BUILTINS: LazyLock<FxHashMap<&'static str, BuiltinInfo>> = LazyLock::new(|| {
    let mut map = FxHashMap::default();
    
    // === LibcAlias: direct libc function calls ===
    
    // String and memory functions
    map.insert("__builtin_memcpy", BuiltinInfo { kind: BuiltinKind::LibcAlias("memcpy") });
    map.insert("__builtin_memmove", BuiltinInfo { kind: BuiltinKind::LibcAlias("memmove") });
    map.insert("__builtin_memset", BuiltinInfo { kind: BuiltinKind::LibcAlias("memset") });
    map.insert("__builtin_memcmp", BuiltinInfo { kind: BuiltinKind::LibcAlias("memcmp") });
    map.insert("__builtin_strlen", BuiltinInfo { kind: BuiltinKind::LibcAlias("strlen") });
    map.insert("__builtin_strcpy", BuiltinInfo { kind: BuiltinKind::LibcAlias("strcpy") });
    map.insert("__builtin_strncpy", BuiltinInfo { kind: BuiltinKind::LibcAlias("strncpy") });
    map.insert("__builtin_strcmp", BuiltinInfo { kind: BuiltinKind::LibcAlias("strcmp") });
    map.insert("__builtin_strncmp", BuiltinInfo { kind: BuiltinKind::LibcAlias("strncmp") });
    map.insert("__builtin_strcat", BuiltinInfo { kind: BuiltinKind::LibcAlias("strcat") });
    map.insert("__builtin_strncat", BuiltinInfo { kind: BuiltinKind::LibcAlias("strncat") });
    map.insert("__builtin_strchr", BuiltinInfo { kind: BuiltinKind::LibcAlias("strchr") });
    map.insert("__builtin_strrchr", BuiltinInfo { kind: BuiltinKind::LibcAlias("strrchr") });
    map.insert("__builtin_strstr", BuiltinInfo { kind: BuiltinKind::LibcAlias("strstr") });
    
    // Math functions (just a few examples, add more as needed)
    map.insert("__builtin_abs", BuiltinInfo { kind: BuiltinKind::LibcAlias("abs") });
    map.insert("__builtin_labs", BuiltinInfo { kind: BuiltinKind::LibcAlias("labs") });
    map.insert("__builtin_llabs", BuiltinInfo { kind: BuiltinKind::LibcAlias("llabs") });
    map.insert("__builtin_fabs", BuiltinInfo { kind: BuiltinKind::LibcAlias("fabs") });
    map.insert("__builtin_sqrt", BuiltinInfo { kind: BuiltinKind::LibcAlias("sqrt") });
    map.insert("__builtin_pow", BuiltinInfo { kind: BuiltinKind::LibcAlias("pow") });
    
    // I/O functions
    map.insert("__builtin_printf", BuiltinInfo { kind: BuiltinKind::LibcAlias("printf") });
    map.insert("__builtin_fprintf", BuiltinInfo { kind: BuiltinKind::LibcAlias("fprintf") });
    map.insert("__builtin_sprintf", BuiltinInfo { kind: BuiltinKind::LibcAlias("sprintf") });
    map.insert("__builtin_snprintf", BuiltinInfo { kind: BuiltinKind::LibcAlias("snprintf") });
    
    // Memory allocation
    map.insert("__builtin_malloc", BuiltinInfo { kind: BuiltinKind::LibcAlias("malloc") });
    map.insert("__builtin_calloc", BuiltinInfo { kind: BuiltinKind::LibcAlias("calloc") });
    map.insert("__builtin_realloc", BuiltinInfo { kind: BuiltinKind::LibcAlias("realloc") });
    map.insert("__builtin_free", BuiltinInfo { kind: BuiltinKind::LibcAlias("free") });
    
    // Process control
    map.insert("__builtin_exit", BuiltinInfo { kind: BuiltinKind::LibcAlias("exit") });
    map.insert("__builtin_abort", BuiltinInfo { kind: BuiltinKind::LibcAlias("abort") });
    
    // === Identity: return first argument ===
    
    for &name in &["__builtin_expect", "__builtin_expect_with_probability",
                   "__builtin_assume_aligned", "__builtin_assume"] {
        map.insert(name, BuiltinInfo { kind: BuiltinKind::Identity });
    }
    
    // === ConstantF64: compile-time float constants ===
    
    map.insert("__builtin_nan", BuiltinInfo { kind: BuiltinKind::ConstantF64(f64::NAN) });
    map.insert("__builtin_nanf", BuiltinInfo { kind: BuiltinKind::ConstantF64(f64::NAN) });
    map.insert("__builtin_nanl", BuiltinInfo { kind: BuiltinKind::ConstantF64(f64::NAN) });
    map.insert("__builtin_inf", BuiltinInfo { kind: BuiltinKind::ConstantF64(f64::INFINITY) });
    map.insert("__builtin_inff", BuiltinInfo { kind: BuiltinKind::ConstantF64(f64::INFINITY) });
    map.insert("__builtin_infl", BuiltinInfo { kind: BuiltinKind::ConstantF64(f64::INFINITY) });
    map.insert("__builtin_huge_val", BuiltinInfo { kind: BuiltinKind::ConstantF64(f64::INFINITY) });
    map.insert("__builtin_huge_valf", BuiltinInfo { kind: BuiltinKind::ConstantF64(f64::INFINITY) });
    map.insert("__builtin_huge_vall", BuiltinInfo { kind: BuiltinKind::ConstantF64(f64::INFINITY) });
    
    // === Intrinsic: target-specific operations ===
    
    // Bit manipulation
    for &(name, intrinsic) in &[
        ("__builtin_clz", BuiltinIntrinsic::Clz),
        ("__builtin_clzl", BuiltinIntrinsic::Clz),
        ("__builtin_clzll", BuiltinIntrinsic::Clz),
        ("__builtin_ctz", BuiltinIntrinsic::Ctz),
        ("__builtin_ctzl", BuiltinIntrinsic::Ctz),
        ("__builtin_ctzll", BuiltinIntrinsic::Ctz),
        ("__builtin_popcount", BuiltinIntrinsic::Popcount),
        ("__builtin_popcountl", BuiltinIntrinsic::Popcount),
        ("__builtin_popcountll", BuiltinIntrinsic::Popcount),
        ("__builtin_ffs", BuiltinIntrinsic::Ffs),
        ("__builtin_ffsl", BuiltinIntrinsic::Ffs),
        ("__builtin_ffsll", BuiltinIntrinsic::Ffs),
        ("__builtin_parity", BuiltinIntrinsic::Parity),
        ("__builtin_parityl", BuiltinIntrinsic::Parity),
        ("__builtin_parityll", BuiltinIntrinsic::Parity),
        ("__builtin_clrsb", BuiltinIntrinsic::Clrsb),
        ("__builtin_clrsbl", BuiltinIntrinsic::Clrsb),
        ("__builtin_clrsbll", BuiltinIntrinsic::Clrsb),
        ("__builtin_bswap16", BuiltinIntrinsic::Bswap16),
        ("__builtin_bswap32", BuiltinIntrinsic::Bswap32),
        ("__builtin_bswap64", BuiltinIntrinsic::Bswap64),
    ] {
        map.insert(name, BuiltinInfo { kind: BuiltinKind::Intrinsic(intrinsic) });
    }
    
    // Overflow arithmetic
    for &(name, intrinsic) in &[
        ("__builtin_add_overflow", BuiltinIntrinsic::AddOverflow),
        ("__builtin_sub_overflow", BuiltinIntrinsic::SubOverflow),
        ("__builtin_mul_overflow", BuiltinIntrinsic::MulOverflow),
        ("__builtin_sadd_overflow", BuiltinIntrinsic::SAddOverflow),
        ("__builtin_ssub_overflow", BuiltinIntrinsic::SSubOverflow),
        ("__builtin_smul_overflow", BuiltinIntrinsic::SMulOverflow),
        ("__builtin_uadd_overflow", BuiltinIntrinsic::UAddOverflow),
        ("__builtin_usub_overflow", BuiltinIntrinsic::USubOverflow),
        ("__builtin_umul_overflow", BuiltinIntrinsic::UMulOverflow),
        ("__builtin_add_overflow_p", BuiltinIntrinsic::AddOverflowP),
        ("__builtin_sub_overflow_p", BuiltinIntrinsic::SubOverflowP),
        ("__builtin_mul_overflow_p", BuiltinIntrinsic::MulOverflowP),
    ] {
        map.insert(name, BuiltinInfo { kind: BuiltinKind::Intrinsic(intrinsic) });
    }
    
    // Floating-point classification
    for &(name, intrinsic) in &[
        ("__builtin_fpclassify", BuiltinIntrinsic::FpClassify),
        ("__builtin_isnan", BuiltinIntrinsic::IsNan),
        ("__builtin_isinf", BuiltinIntrinsic::IsInf),
        ("__builtin_isfinite", BuiltinIntrinsic::IsFinite),
        ("__builtin_isnormal", BuiltinIntrinsic::IsNormal),
        ("__builtin_signbit", BuiltinIntrinsic::SignBit),
        ("__builtin_isinf_sign", BuiltinIntrinsic::IsInfSign),
        ("__builtin_isgreater", BuiltinIntrinsic::Isgreater),
        ("__builtin_isgreaterequal", BuiltinIntrinsic::Isgreaterequal),
        ("__builtin_isless", BuiltinIntrinsic::Isless),
        ("__builtin_islessequal", BuiltinIntrinsic::Islessequal),
        ("__builtin_islessgreater", BuiltinIntrinsic::Islessgreater),
        ("__builtin_isunordered", BuiltinIntrinsic::Isunordered),
    ] {
        map.insert(name, BuiltinInfo { kind: BuiltinKind::Intrinsic(intrinsic) });
    }
    
    // Complex numbers
    for &(name, intrinsic) in &[
        ("__builtin_creal", BuiltinIntrinsic::ComplexReal),
        ("__builtin_crealf", BuiltinIntrinsic::ComplexReal),
        ("__builtin_creall", BuiltinIntrinsic::ComplexReal),
        ("__builtin_cimag", BuiltinIntrinsic::ComplexImag),
        ("__builtin_cimagf", BuiltinIntrinsic::ComplexImag),
        ("__builtin_cimagl", BuiltinIntrinsic::ComplexImag),
        ("__builtin_conj", BuiltinIntrinsic::ComplexConj),
        ("__builtin_conjf", BuiltinIntrinsic::ComplexConj),
        ("__builtin_conjl", BuiltinIntrinsic::ComplexConj),
        ("__builtin_complex", BuiltinIntrinsic::ComplexConstruct),
    ] {
        map.insert(name, BuiltinInfo { kind: BuiltinKind::Intrinsic(intrinsic) });
    }
    
    // Variadic arguments
    map.insert("__builtin_va_start", BuiltinInfo { kind: BuiltinKind::Intrinsic(BuiltinIntrinsic::VaStart) });
    map.insert("__builtin_va_end", BuiltinInfo { kind: BuiltinKind::Intrinsic(BuiltinIntrinsic::VaEnd) });
    map.insert("__builtin_va_copy", BuiltinInfo { kind: BuiltinKind::Intrinsic(BuiltinIntrinsic::VaCopy) });
    map.insert("__builtin_va_arg_pack", BuiltinInfo { kind: BuiltinKind::Intrinsic(BuiltinIntrinsic::VaArgPack) });
    map.insert("__builtin_va_arg_pack_len", BuiltinInfo { kind: BuiltinKind::Intrinsic(BuiltinIntrinsic::VaArgPackLen) });
    
    // Alloca
    map.insert("__builtin_alloca", BuiltinInfo { kind: BuiltinKind::Intrinsic(BuiltinIntrinsic::Alloca) });
    map.insert("__builtin_alloca_with_align", BuiltinInfo { kind: BuiltinKind::Intrinsic(BuiltinIntrinsic::AllocaWithAlign) });
    
    // Other intrinsics
    map.insert("__sync_synchronize", BuiltinInfo { kind: BuiltinKind::Intrinsic(BuiltinIntrinsic::Fence) });
    map.insert("__builtin_return_address", BuiltinInfo { kind: BuiltinKind::Intrinsic(BuiltinIntrinsic::ReturnAddress) });
    map.insert("__builtin_frame_address", BuiltinInfo { kind: BuiltinKind::Intrinsic(BuiltinIntrinsic::FrameAddress) });
    map.insert("__builtin_thread_pointer", BuiltinInfo { kind: BuiltinKind::Intrinsic(BuiltinIntrinsic::ThreadPointer) });
    map.insert("__builtin_constant_p", BuiltinInfo { kind: BuiltinKind::Intrinsic(BuiltinIntrinsic::ConstantP) });
    map.insert("__builtin_object_size", BuiltinInfo { kind: BuiltinKind::Intrinsic(BuiltinIntrinsic::ObjectSize) });
    map.insert("__builtin_classify_type", BuiltinInfo { kind: BuiltinKind::Intrinsic(BuiltinIntrinsic::ClassifyType) });
    map.insert("__builtin_prefetch", BuiltinInfo { kind: BuiltinKind::Intrinsic(BuiltinIntrinsic::Prefetch) });
    map.insert("__builtin_cpu_init", BuiltinInfo { kind: BuiltinKind::Intrinsic(BuiltinIntrinsic::CpuInit) });
    map.insert("__builtin_cpu_supports", BuiltinInfo { kind: BuiltinKind::Intrinsic(BuiltinIntrinsic::CpuSupports) });
    
    // Fortification wrappers
    for &(name, intrinsic) in &[
        ("__builtin___memcpy_chk", BuiltinIntrinsic::MemcpyChk),
        ("__builtin___memmove_chk", BuiltinIntrinsic::MemmoveChk),
        ("__builtin___memset_chk", BuiltinIntrinsic::MemsetChk),
        ("__builtin___strcpy_chk", BuiltinIntrinsic::StrcpyChk),
        ("__builtin___strncpy_chk", BuiltinIntrinsic::StrncpyChk),
        ("__builtin___sprintf_chk", BuiltinIntrinsic::SprintfChk),
        ("__builtin___snprintf_chk", BuiltinIntrinsic::SnprintfChk),
        ("__builtin___vsprintf_chk", BuiltinIntrinsic::VsprintfChk),
        ("__builtin___vsnprintf_chk", BuiltinIntrinsic::VsnprintfChk),
    ] {
        map.insert(name, BuiltinInfo { kind: BuiltinKind::Intrinsic(intrinsic) });
    }
    
    map
});

/// Check if a name is a recognized builtin function.
///
/// Returns true for:
/// - Names in the static BUILTINS map
/// - `__builtin_choose_expr`, `__builtin_unreachable`, `__builtin_trap` (handled specially)
/// - Pattern-matched `__atomic_*` and `__sync_*` families
pub fn is_builtin(name: &str) -> bool {
    if BUILTINS.contains_key(name) {
        return true;
    }
    
    // Special builtins handled by name in lowerer
    if matches!(name, "__builtin_choose_expr" | "__builtin_unreachable" | "__builtin_trap") {
        return true;
    }
    
    // Atomic and sync families (handled by lowerer's expr_atomics.rs)
    if name.starts_with("__atomic_") || name.starts_with("__sync_") {
        return true;
    }
    
    // x86 SIMD intrinsics (_mm_* family)
    if name.starts_with("_mm_") {
        return true;
    }
    
    false
}

/// Get builtin information for a name.
///
/// Returns None for unknown names (which may be user-defined functions).
pub fn get_builtin_info(name: &str) -> Option<&'static BuiltinInfo> {
    BUILTINS.get(name)
}

/// Resolve a builtin name to its BuiltinInfo (alias for get_builtin_info).
///
/// Used by lowerer's expr_builtins.rs for compatibility.
pub fn resolve_builtin(name: &str) -> Option<&'static BuiltinInfo> {
    get_builtin_info(name)
}

/// Normalize atomic operation names by stripping size suffixes.
///
/// E.g., `__atomic_load_4` -> `__atomic_load`, `__atomic_load_8` -> `__atomic_load`
pub fn normalize_atomic_size_suffix(name: &str) -> &str {
    if name.starts_with("__atomic_") {
        // Strip _N suffix where N is 1, 2, 4, 8, 16
        if let Some(base) = name.strip_suffix("_1")
            .or_else(|| name.strip_suffix("_2"))
            .or_else(|| name.strip_suffix("_4"))
            .or_else(|| name.strip_suffix("_8"))
            .or_else(|| name.strip_suffix("_16"))
        {
            return base;
        }
    }
    name
}

/// Strip size suffix from __sync_* builtin names.
///
/// E.g., `__sync_fetch_and_add_4` -> `__sync_fetch_and_add`
pub fn strip_sync_size_suffix(name: &str) -> &str {
    if name.starts_with("__sync_") {
        // Strip _N suffix where N is 1, 2, 4, 8
        if let Some(base) = name.strip_suffix("_1")
            .or_else(|| name.strip_suffix("_2"))
            .or_else(|| name.strip_suffix("_4"))
            .or_else(|| name.strip_suffix("_8"))
        {
            return base;
        }
    }
    name
}
