# Feature: Semantic Analysis Module Implementation

## Overview

Implement the semantic analysis (`sema`) module for the C compiler frontend. This module sits between parsing and IR lowering, walking the AST to build a rich collection of type metadata, constant values, and function signatures that the lowerer consumes. The pass prioritizes information gathering over strict type checking, emitting diagnostics for detectable errors while allowing the lowerer to handle edge cases.

## Pattern Selected

| Attribute | Value |
|-----------|-------|
| Pattern | Information-Gathering Visitor with Undo-Log Scoping |
| Source | existing_codebase |
| Reference | `src/ir/lowering/func_state.rs` (FuncScopeFrame), `src/common/type_builder.rs` (TypeConvertContext) |
| Rationale | Matches lowerer's undo-log scope pattern; `TypeConvertContext` trait already defines shared type resolution interface; visitor pattern natural for AST traversal |

## Scope

### In Scope
- `SemanticAnalyzer` struct with `new()`, `analyze()`, `into_result()`, `set_diagnostics()`, `take_diagnostics()`
- `SemaResult` with `functions`, `type_context`, `expr_types`, `const_values`
- `TypeContext` with undo-log scope management (typedefs, struct_layouts, enum_constants)
- `ExprTypeChecker` for all 43 `Expr` variants with memoization
- `SemaConstEval` for compile-time evaluation (sizeof, casts, binary ops, enum constants)
- `builtins.rs` static database for `__builtin_*` and `_mm_*` intrinsics
- `TypeConvertContext` trait implementation
- `-Wreturn-type` control flow analysis
- Implicit function declaration handling
- Pointer/float type incompatibility checking (C11 6.5.16.1p1)
- Pointer subtraction operand compatibility checking (C11 6.5.6p3)

### Out of Scope
- Full type checking beyond pointer/float incompatibility (deferred to lowerer)
- Redeclaration checking (future enhancement per critique)
- Control flow validation for break/continue/case/default (future enhancement)
- VLA support in constant evaluation (handled in lowerer)
- Linkage validation (future enhancement)

## Decomposition

```
src/frontend/sema/
├── mod.rs              # Re-exports, SemaResult, FunctionInfo definitions
├── analysis.rs         # SemanticAnalyzer: main pass, TypeConvertContext impl
├── type_context.rs     # TypeContext: struct layouts, typedefs, enum constants, scope mgmt
├── type_checker.rs     # ExprTypeChecker: expression CType inference
├── const_eval.rs       # SemaConstEval: compile-time constant evaluation
└── builtins.rs         # Static builtin database (BuiltinInfo, BuiltinKind, BuiltinIntrinsic)
```

## Dependency Graph

```
                    common/types.rs (CType, IrType, StructLayout)
                    common/type_builder.rs (TypeConvertContext trait)
                    common/symbol_table.rs (SymbolTable)
                    common/const_arith.rs, common/const_eval.rs
                           │
                           ▼
┌─────────────────────────────────────────────────────────────────┐
│                        type_context.rs                          │
│  TypeContext, TypeScopeFrame, FunctionTypedefInfo               │
│  (no deps on other sema modules)                                │
└─────────────────────────────────────────────────────────────────┘
                           │
                           ▼
┌─────────────────────────────────────────────────────────────────┐
│                        builtins.rs                              │
│  BuiltinInfo, BuiltinKind, BuiltinIntrinsic, BUILTINS map       │
│  (no deps on other sema modules)                                │
└─────────────────────────────────────────────────────────────────┘
                           │
                           ▼
┌─────────────────────────────────────────────────────────────────┐
│                        const_eval.rs                            │
│  SemaConstEval                                                  │
│  (depends on type_context for sizeof struct lookups)            │
└─────────────────────────────────────────────────────────────────┘
                           │
                           ▼
┌─────────────────────────────────────────────────────────────────┐
│                        type_checker.rs                          │
│  ExprTypeChecker                                                │
│  (depends on type_context, builtins)                            │
└─────────────────────────────────────────────────────────────────┘
                           │
                           ▼
┌─────────────────────────────────────────────────────────────────┐
│                        analysis.rs                              │
│  SemanticAnalyzer, impl TypeConvertContext                      │
│  (depends on all above + DiagnosticEngine)                      │
└─────────────────────────────────────────────────────────────────┘
                           │
                           ▼
┌─────────────────────────────────────────────────────────────────┐
│                          mod.rs                                 │
│  SemaResult, FunctionInfo, pub use re-exports                   │
└─────────────────────────────────────────────────────────────────┘
```

## High-Level Specification

**Acceptance Criteria:**

1. Given a valid C AST, when `SemanticAnalyzer::analyze()` runs, then `SemaResult` contains complete function signatures, type context, expression types, and constant values
2. Given an undeclared identifier, when referenced in expression, then emit error "undeclared identifier 'X'"
3. Given an incomplete struct type in a variable definition, when processed, then emit error "storage size of 'struct X' isn't known"
4. Given invalid member access `.field` on non-struct, then emit error "'type' has no member named 'field'"
5. Given negative array size in declaration, then emit error "size of array is negative"
6. Given incompatible pointer/float conversion in assignment, then emit error per C11 6.5.16.1p1
7. Given non-void function without return path, then emit `-Wreturn-type` warning
8. Given call to unknown function (C89-style), then emit `-Wimplicit-function-declaration` warning and register with `int` return type

**Examples:**

| Scenario | Input | Output |
|----------|-------|--------|
| Success: complete analysis | `int main() { return 0; }` | `SemaResult` with `functions["main"]`, `expr_types` for `0` |
| Error: undeclared | `int f() { return x; }` | Error: "undeclared identifier 'x'" |
| Error: incomplete struct | `struct S; struct S x;` | Error: "storage size of 'struct S' isn't known" |
| Error: invalid member | `int x; x.field;` | Error: "'int' has no member named 'field'" |
| Warning: implicit decl | `void f() { printf("hi"); }` | Warning: "implicit declaration of function 'printf'" |
| Warning: no return | `int f() { }` | Warning: "control reaches end of non-void function" |

## Flow Pseudocode

```
FEATURE FLOW: Semantic Analysis Pass
====================================

ENTRY: SemanticAnalyzer::analyze(&mut self, tu: &TranslationUnit)
INPUT: Parsed AST (TranslationUnit)
OUTPUT: Result<(), usize> (Ok if no errors, Err(count) otherwise)

FLOW:
─────

1. ITERATE TOP-LEVEL DECLARATIONS
   │
   FOR decl IN tu.decls:
   │
   ├─► MATCH decl:
   │       FunctionDef(fd) → analyze_function_def(fd)
   │       Declaration(d) → analyze_declaration(d)
   │       TopLevelAsm(_) → (no-op)
   │   # pf:ensures:analysis.complete All decls processed

2. ANALYZE FUNCTION DEFINITION
   │
   ├─► Push symbol table scope
   ├─► Push type context scope
   ├─► Register function signature in result.functions
   ├─► Analyze parameters (add to symbol table)
   ├─► Analyze body via analyze_compound_stmt()
   ├─► Check -Wreturn-type via can_fall_through()
   ├─► Pop type context scope
   └─► Pop symbol table scope
       # pf:ensures:func.scoped Scopes properly balanced

3. ANALYZE DECLARATION
   │
   ├─► Collect enum constants from type spec
   ├─► Resolve base type via type_spec_to_ctype()
   ├─► IF typedef: store in type_context.typedefs
   ├─► IF variable:
   │       Build full CType with derived declarators
   │       Check for incomplete struct/union
   │       Register in symbol table
   ├─► IF function prototype:
   │       Register in result.functions with is_defined=false
   └─► Analyze initializers if present
       # pf:ensures:decl.registered All symbols registered

4. ANALYZE EXPRESSION (Bottom-Up)
   │
   ├─► Recurse into sub-expressions first
   ├─► Check identifier references:
   │       Symbol table → OK
   │       Enum constant → OK
   │       Builtin → OK
   │       Function → OK
   │       None → Error "undeclared identifier"
   ├─► For function calls to unknown: emit -Wimplicit-function-declaration
   ├─► Call annotate_expr_type() → ExprTypeChecker.infer_expr_ctype()
   └─► Call annotate_const_value() → SemaConstEval.eval()
       # pf:ensures:expr.annotated expr_types and const_values populated

5. RETURN RESULT
   │
   └─► IF error_count > 0: RETURN Err(error_count)
       ELSE: RETURN Ok(())

ERROR PATHS:
────────────
• Undeclared identifier → Error with span, continue analysis
• Incomplete type → Error with span, continue analysis
• Invalid member access → Error with span, continue analysis
• Negative array size → Error with span, continue analysis
• Pointer/float incompatibility → Error with span, continue analysis
```

## Key Functions

### SemanticAnalyzer::analyze (Tier 2)

```
FUNCTION: analyze
PURPOSE: Main entry point - walk entire AST collecting type info
COMPLEXITY: Multi-phase (decl analysis, stmt recursion, expr annotation)
=====================================

function analyze(&mut self, tu: &TranslationUnit) -> Result<(), usize>:
    # pf:requires:analyze.valid_ast AST must be from successful parse
    # pf:requires:analyze.diagnostics DiagnosticEngine must be set if errors expected

    FOR decl IN &tu.decls:
        MATCH decl:
            ExternalDecl::FunctionDef(fd) => self.analyze_function_def(fd)
            ExternalDecl::Declaration(d) => self.analyze_declaration(d)
            ExternalDecl::TopLevelAsm(_) => ()  // no semantic content

    IF self.error_count() > 0:
        RETURN Err(self.error_count())
    ELSE:
        RETURN Ok(())

    # pf:ensures:analyze.complete All AST nodes visited
    # pf:ensures:analyze.result_populated SemaResult has all collected data
    # pf:never:analyze.panic NEVER panic on malformed AST
```

### TypeContext::pop_scope (Tier 2)

```
FUNCTION: pop_scope
PURPOSE: Restore TypeContext state using undo-log
COMPLEXITY: Must handle forward-decl vs full-def precedence
=====================================

function pop_scope(&mut self):
    # pf:requires:scope.has_frame scope_stack.len() > 0

    frame = self.scope_stack.borrow_mut().pop().unwrap()

    // Remove added entries
    FOR key IN frame.enums_added:
        self.enum_constants.remove(&key)
    FOR key IN frame.struct_layouts_added:
        self.struct_layouts.borrow_mut().remove(&key)
    FOR key IN frame.typedefs_added:
        self.typedefs.remove(&key)
    FOR key IN frame.ctype_cache_added:
        self.ctype_cache.borrow_mut().remove(&key)
    FOR key IN frame.typedef_alignments_added:
        self.typedef_alignments.remove(&key)

    // Restore shadowed entries
    FOR (key, old_layout) IN frame.struct_layouts_shadowed:
        // CRITICAL: Don't restore forward-decl over full definition
        IF old_layout.fields.is_empty():
            IF let Some(current) = self.struct_layouts.borrow().get(&key):
                IF !current.fields.is_empty():
                    CONTINUE
        self.struct_layouts.borrow_mut().insert(key, old_layout)

    FOR (key, old_ty) IN frame.typedefs_shadowed:
        self.typedefs.insert(key, old_ty)
    FOR (key, old_ct) IN frame.ctype_cache_shadowed:
        self.ctype_cache.borrow_mut().insert(key, old_ct)
    FOR (key, old_align) IN frame.typedef_alignments_shadowed:
        self.typedef_alignments.insert(key, old_align)

    # pf:ensures:scope.restored State matches pre-push
    # pf:never:scope.def_overwrite NEVER overwrite full struct def with forward-decl
```

### ExprTypeChecker::infer_expr_ctype (Tier 2)

```
FUNCTION: infer_expr_ctype
PURPOSE: Infer CType for any AST expression
COMPLEXITY: 43 expression variants, must handle all
=====================================

function infer_expr_ctype(&self, expr: &Expr) -> Option<CType>:
    # pf:requires:type_check.valid_borrows All borrowed refs valid
    
    // Fast path: memoization cache
    IF let Some(cache) = self.expr_types:
        IF let Some(ty) = cache.get(&expr.id()):
            RETURN Some(ty.clone())

    result = MATCH expr:
        Expr::IntLiteral(val, _) => Some(self.int_literal_type(*val))
        Expr::FloatLiteral(_, _) => Some(CType::Double)
        Expr::FloatLiteralF32(_, _) => Some(CType::Float)
        Expr::FloatLiteralLongDouble(_, _, _) => Some(CType::LongDouble)
        Expr::StringLiteral(_, _) => Some(CType::Pointer(Box::new(CType::Char), Default))
        Expr::WideStringLiteral(_, _) => Some(CType::Pointer(Box::new(CType::Int), Default))
        Expr::CharLiteral(_, _) => Some(CType::Int)
        
        Expr::Identifier(name, _) => self.resolve_identifier_type(name)
        
        Expr::BinaryOp(op, lhs, rhs, _) => self.infer_binary_op_type(*op, lhs, rhs)
        Expr::UnaryOp(op, inner, _) => self.infer_unary_op_type(*op, inner)
        Expr::PostfixOp(_, inner, _) => self.infer_expr_ctype(inner)
        
        Expr::Cast(ts, _, _) => Some(self.types.resolve_type_spec_to_ctype(ts))
        Expr::FunctionCall(callee, _, _) => self.infer_call_return_type(callee)
        Expr::Sizeof(_, _) | Expr::Alignof(_, _) => Some(CType::ULong)
        
        Expr::MemberAccess(base, field, _) => self.resolve_member_type(base, field, false)
        Expr::PointerMemberAccess(base, field, _) => self.resolve_member_type(base, field, true)
        
        Expr::Conditional(_, then_e, else_e, _) => self.conditional_type(then_e, else_e)
        Expr::GnuConditional(cond, else_e, _) => self.conditional_type(cond, else_e)
        
        Expr::StmtExpr(compound, _) => self.stmt_expr_type(compound)
        Expr::GenericSelection(control, assocs, _) => self.generic_selection_type(control, assocs)
        
        // ... all 43 variants
        _ => None

    RETURN result
    # pf:ensures:type_check.all_variants All Expr variants handled
    # pf:never:type_check.mutate NEVER mutates borrowed state
```

## Supporting Functions

| Function | File | Purpose | Specs |
|----------|------|---------|-------|
| `TypeContext::new()` | type_context.rs | Create with builtin typedefs | seed.platform_aware |
| `TypeContext::push_scope()` | type_context.rs | Push empty undo-log frame | scope.balanced |
| `TypeContext::insert_typedef_scoped()` | type_context.rs | Insert with undo tracking | typedef.shadowed |
| `TypeContext::insert_struct_layout_scoped()` | type_context.rs | Insert with undo tracking | layout.shadowed |
| `TypeContext::next_anon_struct_id()` | type_context.rs | Generate unique ID | id.unique |
| `SemaConstEval::eval()` | const_eval.rs | Evaluate constant expression | const.pure |
| `SemaConstEval::eval_sizeof_type()` | const_eval.rs | Evaluate sizeof(type) | sizeof.accurate |
| `SemaConstEval::eval_alignof_type()` | const_eval.rs | Evaluate alignof(type) | alignof.abi_correct |
| `is_builtin()` | builtins.rs | Check if name is builtin | builtin.complete |
| `get_builtin_info()` | builtins.rs | Get builtin lowering behavior | builtin.correct |
| `can_fall_through()` | analysis.rs | Check if stmt can fall through | return_type.conservative |
| `check_pointer_float_conversion()` | analysis.rs | Check C11 6.5.16.1p1 | conversion.c11_compliant |

## Implementation Order

| Order | Module | Dependencies | Checkpoint |
|-------|--------|--------------|------------|
| 1 | type_context.rs | common/types, common/fx_hash | CP1: scope push/pop, typedef lookup |
| 2 | builtins.rs | (none) | CP1 continued: is_builtin works |
| 3 | const_eval.rs | type_context, common/const_arith, common/const_eval | CP2: sizeof, alignof, binops |
| 4 | type_checker.rs | type_context, builtins | CP3: all 43 Expr variants typed |
| 5 | analysis.rs | all above, common/symbol_table, common/error | CP4: full AST walk, diagnostics |
| 6 | mod.rs | all above | CP5: integration with lowerer |

## Verification Checkpoints

### CP1: After type_context.rs + builtins.rs
- [ ] `TypeContext::new()` seeds platform-appropriate builtin typedefs
- [ ] `push_scope()` / `pop_scope()` properly balanced
- [ ] Typedef shadowing works correctly across scopes
- [ ] Struct layout undo-log doesn't overwrite full def with forward-decl
- [ ] `is_builtin()` recognizes all `__builtin_*` and `__atomic_*` names

### CP2: After const_eval.rs
- [ ] `eval_sizeof_type()` returns correct sizes for all CType variants
- [ ] `eval_alignof_type()` returns ABI-correct alignments (i686 vs LP64)
- [ ] Binary ops on constants use correct signedness/width
- [ ] Enum constants resolve to their i64 values
- [ ] Builtin calls (clz, ctz, bswap, etc.) fold correctly

### CP3: After type_checker.rs
- [ ] All 43 Expr variants return appropriate CType
- [ ] Memoization cache prevents O(2^N) on deep expressions
- [ ] Identifier resolution: symbol table → enum → function → builtin
- [ ] Binary op types follow usual arithmetic conversions
- [ ] Member access resolves through struct layouts
- [ ] GenericSelection matches controlling type correctly

### CP4: After analysis.rs
- [ ] Full AST walk visits all nodes
- [ ] `SemaResult` contains all function signatures
- [ ] `expr_types` populated for all expressions
- [ ] `const_values` populated where evaluable
- [ ] Undeclared identifier emits error
- [ ] Incomplete struct emits error
- [ ] Invalid member access emits error
- [ ] Negative array size emits error
- [ ] Pointer/float incompatibility emits error
- [ ] `-Wreturn-type` warning emits for non-void functions without return

### CP5: Final Integration
- [ ] Lowerer receives `SemaResult` with all expected data
- [ ] `get_expr_ctype()` in lowerer falls back to sema data correctly
- [ ] `eval_const_expr()` in lowerer uses sema cache as fast path
- [ ] All acceptance criteria pass

## Decisions Made

| Question | Decision | Rationale |
|----------|----------|-----------|
| Information gathering vs strict checking? | Gather info, emit only clear errors | Per README: "does not reject programs with type errors" except for clear cases |
| Scope management pattern? | Undo-log (not clone) | O(changes) vs O(total); matches lowerer's FuncScopeFrame |
| Expression walk order? | Bottom-up with memoization | Prevents O(2^N); ensures children annotated before parents |
| Struct forward-decl handling? | Don't overwrite full def | Function body may define struct forward-declared in outer scope |
| `-Wreturn-type` analysis? | Conservative (may false-positive) | Better to warn too much than miss real bugs |
| Pointer/float checking? | Error on implicit conversion | C11 constraint violation must be diagnosed |

## Failure Modes

| Failure | Response | Recovery |
|---------|----------|----------|
| Undeclared identifier | Emit error with span, continue | Use `CType::Int` as fallback type |
| Incomplete struct in variable | Emit error with span, skip declaration | Variable not added to symbol table |
| Invalid member access | Emit error with span, continue | Return `None` type |
| Negative array size | Emit error with span, continue | Treat as unsized array |
| Type inference failure | Return `None` | Caller handles gracefully |
| Const eval failure | Return `None` | Lowerer handles at runtime |
