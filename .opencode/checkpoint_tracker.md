# Sema Module Implementation - Specification Compliance Tracker

This document tracks which specifications from `.opencode/plans/sema-module.spec.yaml` have been satisfied.

## Legend
- ✅ Satisfied
- 🚧 Partial / In Progress  
- ❌ Not Implemented

---

## CP1: type_context.rs + builtins.rs

### type_context.rs Specifications

- ✅ **type_context.new.seeded**: `TypeContext::new()` seeds platform-appropriate builtin typedefs
  - ILP32: `size_t` -> `UInt`, `int64_t` -> `LongLong`
  - LP64: `size_t` -> `ULong`, `int64_t` -> `Long`
  
- ✅ **scope.balanced**: `push_scope()` / `pop_scope()` properly balanced
  - Push creates new `TypeScopeFrame`
  - Pop removes and restores entries
  
- ✅ **scope.restored**: After `pop_scope`, TypeContext state matches pre-push state
  - Undo-log pattern: added entries removed, shadowed entries restored
  
- ✅ **scope.def_overwrite**: NEVER overwrite full struct def with forward-decl
  - `pop_scope` checks: if old_layout.fields.is_empty() && current has fields, skip restore
  
- ✅ **anon_id.unique**: `next_anon_struct_id` returns monotonically increasing unique IDs
  - Uses `Cell<u32>` counter, increments on each call
  
- ✅ **insert_scoped.tracked**: Scoped insertions are tracked in current TypeScopeFrame
  - `insert_typedef_scoped`, `insert_struct_layout_scoped`, `insert_enum_constant_scoped`
  - Records added vs shadowed entries for undo

### builtins.rs Specifications

- ✅ **builtins.complete_coverage**: `is_builtin` returns true for all builtin names
  - Static BUILTINS map with LazyLock
  - Pattern matching for `__atomic_*`, `__sync_*`, `_mm_*`
  - Special cases: `__builtin_choose_expr`, `__builtin_unreachable`, `__builtin_trap`
  
- ✅ **builtins.correct_info**: `get_builtin_info` returns correct lowering behavior
  - `BuiltinKind::LibcAlias` for libc wrappers
  - `BuiltinKind::Identity` for `__builtin_expect`
  - `BuiltinKind::ConstantF64` for `__builtin_nan`, `__builtin_inf`
  - `BuiltinKind::Intrinsic` for target-specific ops
  
- ✅ **builtins.unknown_panic**: NEVER panic for unknown builtin names
  - `get_builtin_info` returns `Option`, None for unknowns
  - `is_builtin` returns false for unknowns

---

## CP2: const_eval.rs

### Specifications

- ❌ **const_eval.pure**: Constant evaluation has no side effects
- ❌ **const_eval.sizeof_accurate**: sizeof returns correct byte count for all CType variants
- ❌ **const_eval.alignof_abi**: alignof returns ABI-correct alignment
- ❌ **const_eval.binop_signedness**: Binary ops preserve correct signedness
- ❌ **const_eval.divide_zero**: NEVER panic on division by zero, return None
- ❌ **const_eval.enum_lookup**: Enum constants resolve to their i64 values

---

## CP3: type_checker.rs

### Specifications

- ❌ **type_check.valid_borrows**: All borrowed references valid for lifetime 'a
- ❌ **type_check.all_variants**: All 43 Expr variants handled
- ❌ **type_check.memoized**: Repeated calls use O(1) cache lookup
- ❌ **type_check.mutate**: NEVER mutates any borrowed state
- ❌ **type_check.arithmetic_conversion**: Binary ops apply C11 6.3.1.8 conversions
- ❌ **type_check.integer_promotion**: Sub-int types promoted per C11 6.3.1.1
- ❌ **type_check.sizeof_ulong**: sizeof and alignof always return CType::ULong

---

## CP4: analysis.rs

### Specifications

- ❌ **analyze.valid_ast**: AST must be from successful parse
- ❌ **analyze.complete_walk**: All AST nodes visited exactly once
- ❌ **analyze.result_populated**: SemaResult contains all data
- ❌ **analyze.panic**: NEVER panic on malformed AST
- ❌ **analyze.leak_engine**: NEVER drop DiagnosticEngine without returning
- ❌ **analyze_expr.valid_expr**: Expression from parsed AST with valid spans
- ❌ **analyze_expr.annotated**: After analyze_expr, expr_types contains entry
- ❌ **analyze_expr.children_first**: Child expressions analyzed before parent
- ❌ **analyze_expr.skip_children**: NEVER skip analyzing child expressions
- ❌ **return_type_check.conservative**: Warning emitted if any path might not return
- ❌ **return_type_check.exempt_void**: Void functions never emit -Wreturn-type
- ❌ **return_type_check.exempt_noreturn**: Noreturn functions never emit warning
- ❌ **return_type_check.exempt_main**: main() never emits -Wreturn-type

---

## CP5: mod.rs Integration

### Specifications

- ❌ **sema.public_interface**: SemanticAnalyzer public API complete
- ❌ **sema.result_struct**: SemaResult output structure defined
- ❌ **sema_lowerer.type_context**: TypeContext ownership transfers to lowerer
- ❌ **sema_lowerer.expr_types**: Lowerer uses expr_types as O(1) fallback
- ❌ **sema_lowerer.const_values**: Lowerer uses const_values as O(1) fast path

---

## Feature-Level Acceptance Criteria

- ❌ **AC1**: Given valid C AST, SemaResult contains complete data
- ❌ **AC2**: Undeclared identifier emits error 'undeclared identifier X'
- ❌ **AC3**: Incomplete struct emits error 'storage size isn't known'
- ❌ **AC4**: Invalid member access emits error 'type has no member named field'
- ❌ **AC5**: Negative array size emits error 'size of array is negative'
- ❌ **AC6**: Pointer/float incompatibility emits error per C11 6.5.16.1p1
- ❌ **AC7**: Non-void function without return emits -Wreturn-type warning
- ❌ **AC8**: Call to unknown function emits -Wimplicit-function-declaration warning

---

## Summary

**Completed**: CP1 (type_context.rs + builtins.rs)
**Remaining**: CP2 (const_eval.rs), CP3 (type_checker.rs), CP4 (analysis.rs), CP5 (mod.rs)

Last Updated: Starting implementation
