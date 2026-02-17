# Comprehensive Semantic Analysis Critique: Architectural & Global Issues

This document provides a comprehensive analysis of high-impact bugs and architectural flaws in the semantic analyzer (`src/frontend/sema/`). Beyond localized bugs, this critique identifies systemic issues in declaration handling, scope management, type checking, and control flow validation.

---

## CATASTROPHIC: No Redeclaration Checking Whatsoever

**Location**: `symbol_table.rs:45-49`, `analysis.rs:234-238`, `analysis.rs:501-505`

**Issue**: The symbol table's `declare()` method **silently overwrites** existing symbols without any compatibility checking. This violates C11 6.7p3 which requires that redeclarations of the same identifier must be compatible. The semantic analyzer accepts:

```c
int x = 5;
double x = 3.14;  // SHOULD ERROR: conflicting types for 'x'
```

And:

```c
int f(int x);
double f(double x);  // SHOULD ERROR: conflicting types for 'f'
```

**Evidence**:
```rust:45:49:src/common/symbol_table.rs
pub fn declare(&mut self, symbol: Symbol) {
    if let Some(scope) = self.scopes.last_mut() {
        scope.symbols.insert(symbol.name.clone(), symbol);
    }
}
```

The `insert()` call replaces any existing symbol with the same name in the current scope. There is **no check** for:
- Type compatibility
- Linkage compatibility (extern vs static)
- Tentative definition rules (C11 6.9.2)
- Function signature compatibility

**Impact**: CATASTROPHIC - Compiler accepts invalid programs that should be rejected

**Scope of Damage**:
1. Variable redeclarations with different types are silently accepted
2. Function redeclarations with incompatible signatures are silently accepted
3. Multiple function definitions are accepted (should error per C11 6.9p5)
4. Static/extern linkage conflicts are not detected
5. Tentative definitions (e.g., `int x; int x = 5;`) work by accident but aren't validated

**Test Cases That Should Fail But Pass**:
```c
// Test 1: Variable type mismatch
int x;
float x;  // Must reject

// Test 2: Function return type mismatch
int foo();
void foo() { }  // Must reject

// Test 3: Function parameter mismatch
void bar(int x);
void bar(float x) { }  // Must reject

// Test 4: Linkage mismatch
extern int y;
static int y = 5;  // Must reject

// Test 5: Multiple definitions
int z = 1;
int z = 2;  // Must reject (not tentative)
```

**Fix Required**: Complete redeclaration validation system:
1. Add `declare_with_checking()` that validates against existing declarations
2. Implement type compatibility checking per C11 6.2.7
3. Implement tentative definition tracking per C11 6.9.2
4. Track linkage (static/extern/none) and validate consistency
5. Emit proper diagnostics with both declaration locations

---

## CATASTROPHIC: Function Definitions Not Validated Against Declarations

**Location**: `analysis.rs:200-238`

**Issue**: When analyzing a function definition, the code **unconditionally replaces** the function table entry (line 226) without validating that the definition matches any prior declaration. This violates C11 6.9.1p4 which requires that if a function is declared with a prototype, the definition must be compatible with that prototype.

**Evidence**:
```rust:213:226:src/frontend/sema/analysis.rs
// Preserve noreturn from a prior declaration (e.g., the prototype may have
// __attribute__((noreturn)) even if the definition doesn't repeat it).
let prior_noreturn = self.result.functions.get(&func.name)
    .is_some_and(|fi| fi.is_noreturn);
let func_info = FunctionInfo {
    return_type: return_type.clone(),
    params: params.clone(),
    variadic: func.variadic,
    is_defined: true,
    is_noreturn: func.attrs.is_noreturn() || prior_noreturn,
};

// Register in function table
self.result.functions.insert(func.name.clone(), func_info);
```

The code only preserves `is_noreturn` from the prior declaration. It **completely ignores**:
- Return type compatibility
- Parameter count compatibility
- Parameter type compatibility
- Variadic flag compatibility

**Test Cases That Should Fail But Pass**:
```c
// Test 1: Return type mismatch
int foo();
void foo() { }  // MUST ERROR: conflicting return types

// Test 2: Parameter count mismatch
void bar(int x, int y);
void bar(int x) { }  // MUST ERROR: conflicting parameter counts

// Test 3: Parameter type mismatch
void baz(int x);
void baz(float x) { }  // MUST ERROR: conflicting parameter types

// Test 4: Variadic mismatch
void qux(int x, ...);
void qux(int x) { }  // MUST ERROR: conflicting variadic specifications

// Test 5: Non-prototype declaration vs prototype definition
int func();  // old-style non-prototype
int func(int x) { return x; }  // Should be compatible, but not validated
```

**Impact**: CATASTROPHIC - Definition-declaration mismatches silently accepted

**Fix Required**:
1. Before `insert()` at line 226, check if `self.result.functions.contains_key(&func.name)`
2. If exists, validate compatibility:
   - Return types must be compatible
   - Parameter counts must match (or definition can be more specific)
   - Parameter types must be compatible
   - Variadic must match
3. Emit error with both locations if incompatible
4. Handle old-style declarations (empty param list) specially per C11 6.7.6.3p15

---

## CRITICAL: Multiple Function Definitions Accepted

**Location**: `analysis.rs:200-282`, no check for `is_defined`

**Issue**: The analyzer never checks if `is_defined` is already true before setting it. Per C11 6.9p5, "There shall be no more than one external definition for each identifier." Multiple definitions of the same function are silently accepted.

**Test Case**:
```c
int foo() { return 1; }
int foo() { return 2; }  // MUST ERROR: redefinition of 'foo'
```

The semantic analyzer will accept both definitions and the **second one wins** in the function table.

**Evidence**: At line 221, `is_defined` is set to `true` unconditionally without checking if a prior definition exists.

**Impact**: CRITICAL - One Definition Rule violated

**Fix**: Before line 226, check:
```rust
if let Some(existing) = self.result.functions.get(&func.name) {
    if existing.is_defined {
        self.diagnostics.borrow_mut().error(
            format!("redefinition of function '{}'", func.name),
            func.span,
        );
        // Consider adding a note pointing to the previous definition
        return;
    }
    // Validate compatibility here
}
```

---

## CRITICAL: No Validation of Break/Continue Context

**Location**: `analysis.rs:899`, no tracking of loop/switch context

**Issue**: The semantic analyzer accepts `break` and `continue` statements **anywhere**, including at file scope, outside of loops/switches. Per C11 6.8.6.2p1, "A break statement shall appear only in or as a switch body or loop body."

**Test Cases That Should Fail But Pass**:
```c
// Test 1: break at file scope
break;  // MUST ERROR: break outside loop or switch

// Test 2: continue outside loop
void f() { continue; }  // MUST ERROR: continue outside loop

// Test 3: break in wrong context
void g() {
    if (x) break;  // MUST ERROR: break not in loop/switch
}

// Test 4: continue in switch (common mistake)
switch (x) {
    case 1: continue;  // MUST ERROR: continue not in loop
}
```

**Current Code**:
```rust:899:899:src/frontend/sema/analysis.rs
Stmt::Break(_) | Stmt::Continue(_) | Stmt::Goto(_, _) => {}
```

The analyzer simply ignores these statements during analysis.

**Impact**: CRITICAL - Invalid control flow accepted

**Fix Required**:
1. Add loop/switch depth tracking to `SemanticAnalyzer`
2. Increment depth on entering loop/switch, decrement on exit
3. In `analyze_stmt`, check depth for `break`/`continue`:
   ```rust
   Stmt::Break(span) => {
       if self.loop_or_switch_depth == 0 {
           self.diagnostics.borrow_mut().error(
               "break statement not within loop or switch",
               *span,
           );
       }
   }
   Stmt::Continue(span) => {
       if self.loop_depth == 0 {
           self.diagnostics.borrow_mut().error(
               "continue statement not within loop",
               *span,
           );
       }
   }
   ```

---

## CRITICAL: No Validation of Case/Default Statements

**Location**: `analysis.rs:881-892`, no tracking of switch context

**Issue**: The semantic analyzer accepts `case` and `default` labels **anywhere**, including outside of switch statements. Per C11 6.8.4.2p3, "A case or default label shall appear only in a switch statement."

**Test Cases That Should Fail But Pass**:
```c
// Test 1: case outside switch
void f() {
    case 5: return;  // MUST ERROR: case label not within switch
}

// Test 2: default outside switch
void g() {
    default: return;  // MUST ERROR: default label not within switch
}

// Test 3: nested cases without nested switch
switch (x) {
    if (y) {
        case 10: break;  // Actually valid in C! (Duff's device)
    }
}
```

**Current Code**:
```rust:881:892:src/frontend/sema/analysis.rs
Stmt::Case(expr, body, _) => {
    self.analyze_expr(expr);
    self.analyze_stmt(body);
}
Stmt::CaseRange(low, high, body, _) => {
    self.analyze_expr(low);
    self.analyze_expr(high);
    self.analyze_stmt(body);
}
Stmt::Default(body, _) => {
    self.analyze_stmt(body);
}
```

No validation that we're inside a switch.

**Impact**: CRITICAL - Invalid switch labels accepted

**Fix Required**:
1. Track switch depth in `SemanticAnalyzer`
2. Validate that case/default appears within switch:
   ```rust
   Stmt::Case(expr, body, span) => {
       if self.switch_depth == 0 {
           self.diagnostics.borrow_mut().error(
               "case label not within a switch statement",
               *span,
           );
       }
       self.analyze_expr(expr);
       self.analyze_stmt(body);
   }
   ```

---

## CRITICAL: No Duplicate Case Label Detection

**Location**: `analysis.rs:881-883`, no tracking of case values

**Issue**: The semantic analyzer never checks for duplicate case labels within the same switch statement. Per C11 6.8.4.2p3, "No two of the case constant expressions in the same switch statement shall have the same value after conversion."

**Test Case That Should Fail But Passes**:
```c
switch (x) {
    case 1: printf("one\n"); break;
    case 1: printf("uno\n"); break;  // MUST ERROR: duplicate case value
}
```

**Impact**: CRITICAL - Undefined behavior in generated code

**Fix Required**:
1. Track set of case values when entering switch
2. Check each case value for duplicates:
   ```rust
   Stmt::Switch(expr, body, _) => {
       self.analyze_expr(expr);
       self.switch_case_values.push(FxHashSet::default());
       self.analyze_stmt(body);
       self.switch_case_values.pop();
   }
   Stmt::Case(expr, body, span) => {
       if let Some(val) = self.eval_const_expr(expr) {
           if let Some(cases) = self.switch_case_values.last_mut() {
               if !cases.insert(val) {
                   self.diagnostics.borrow_mut().error(
                       format!("duplicate case value '{}'", val),
                       *span,
                   );
               }
           }
       }
       self.analyze_stmt(body);
   }
   ```

---

## CRITICAL: No Validation of Goto Targets

**Location**: `analysis.rs:899`, no label tracking

**Issue**: The semantic analyzer accepts `goto` statements without validating that the target label exists in the same function. Per C11 6.8.6.1p1, "The identifier in a goto statement shall name a label located somewhere in the enclosing function."

**Test Cases That Should Fail But Pass**:
```c
// Test 1: goto to nonexistent label
void f() {
    goto nowhere;  // MUST ERROR: label 'nowhere' undefined
}

// Test 2: goto to label in different function
void g() {
    label: return;
}
void h() {
    goto label;  // MUST ERROR: label not in this function
}

// Test 3: goto into scope with VLA (invalid)
void i() {
    goto skip;
    int vla[n];
    skip: return;  // MUST ERROR: jump into scope of VLA
}
```

**Current Code**:
```rust:899:899:src/frontend/sema/analysis.rs
Stmt::Break(_) | Stmt::Continue(_) | Stmt::Goto(_, _) => {}
```

No validation at all.

**Impact**: CRITICAL - Invalid jumps accepted

**Fix Required**:
1. Track labels declared in current function
2. Track gotos and their targets
3. At end of function, validate all gotos have matching labels
4. Optionally validate VLA scope rules (C11 6.8.6.1p2)

---

## CRITICAL: No Duplicate Label Detection

**Location**: `analysis.rs:893`, no label tracking

**Issue**: The semantic analyzer never checks for duplicate labels within the same function. Per C11 6.8.6.1p2, "Label names shall be unique within a function."

**Test Case That Should Fail But Passes**:
```c
void f() {
    label: printf("first\n");
    label: printf("second\n");  // MUST ERROR: duplicate label 'label'
}
```

**Impact**: CRITICAL - Undefined behavior, compilation errors in backend

**Fix Required**:
1. Track set of labels in current function
2. Check for duplicates when processing labels:
   ```rust
   Stmt::Label(name, body, span) => {
       if !self.current_function_labels.insert(name.clone()) {
           self.diagnostics.borrow_mut().error(
               format!("duplicate label '{}'", name),
               *span,
           );
       }
       self.analyze_stmt(body);
   }
   ```

---

## HIGH: Global vs Local Scope Confusion

**Location**: `analysis.rs:286`, `_is_global` parameter ignored

**Issue**: The `analyze_declaration` function takes an `_is_global: bool` parameter but **never uses it**. This parameter should control whether certain checks apply (e.g., tentative definitions only at file scope, static local variables have different linkage rules).

**Evidence**:
```rust:286:286:src/frontend/sema/analysis.rs
fn analyze_declaration(&mut self, decl: &Declaration, _is_global: bool) {
```

The underscore prefix indicates "intentionally unused."

**Impact**: HIGH - No distinction between file-scope and block-scope declarations

**Missing Validations**:
1. Tentative definitions only valid at file scope (C11 6.9.2)
2. `static` in function parameters is meaningless (should warn)
3. `extern` in block scope has different semantics
4. Initializers for local `extern` declarations (invalid per C11 6.7.9p4)

**Test Cases**:
```c
// Test 1: Tentative definition in function (currently accepted)
void f() {
    int x;  // This is NOT a tentative definition, but uninitialized
    int x = 5;  // Redeclaration - should error
}

// Test 2: extern with initializer in block scope
void g() {
    extern int y = 5;  // INVALID per C11 6.7.9p4
}
```

**Fix**: Use `is_global` to apply scope-specific validation rules

---

## HIGH: No Validation of Initializer Types

**Location**: `analysis.rs:516-537`, only checks pointer-float incompatibility

**Issue**: The semantic analyzer only validates pointer<->float conversions in initializers (lines 519-536), but doesn't check other incompatible type conversions. Per C11 6.7.9p11, "The initializer for a scalar shall be a single expression, optionally enclosed in braces. The initial value of the object is that of the expression (after conversion)."

**Evidence**:
```rust:519:536:src/frontend/sema/analysis.rs
// Check for invalid pointer <-> float conversions in scalar initializers
if let Initializer::Expr(init_expr) = init {
    let var_ty = self.symbol_table.lookup(&init_decl.name)
        .map(|s| s.ty.clone());
    if let Some(var_ty) = var_ty {
        let checker = super::type_checker::ExprTypeChecker {
            symbols: &self.symbol_table,
            types: &self.result.type_context,
            functions: &self.result.functions,
            expr_types: Some(&self.result.expr_types),
        };
        if let Some(init_ty) = checker.infer_expr_ctype(init_expr) {
            self.check_pointer_float_conversion(
                &init_ty, &var_ty, init_expr.span(),
            );
        }
    }
}
```

This only checks pointer-float conversions. Missing checks:
1. Struct assigned to int
2. Array assigned to struct
3. Function assigned to int
4. Void expression as initializer

**Test Cases**:
```c
struct S { int x; };
int a = (struct S){5};  // SHOULD WARN/ERROR: incompatible types

int b[10];
int c = b;  // SHOULD WARN: initialization makes integer from pointer without cast

void f();
int d = f;  // SHOULD WARN: initialization makes integer from function without cast
```

**Fix**: Implement full type compatibility checking for initializers

---

## HIGH: No Static/Extern Linkage Validation

**Location**: Throughout `analysis.rs`, no linkage tracking

**Issue**: The semantic analyzer never validates that linkage specifications (static, extern) are consistent across declarations. Per C11 6.2.2, "If the declaration of a file scope identifier contains the storage-class specifier static, the identifier has internal linkage."

**Test Cases That Should Fail But Pass**:
```c
// Test 1: static followed by extern
static int x;
extern int x;  // SHOULD ERROR: conflicting linkage

// Test 2: extern followed by static
extern int y;
static int y = 5;  // SHOULD ERROR: conflicting linkage

// Test 3: Multiple definitions with static
static int z = 1;
static int z = 2;  // SHOULD ERROR: redefinition

// Test 4: Function linkage mismatch
static int foo();
int foo() { return 1; }  // SHOULD ERROR: non-static definition of static declaration
```

**Impact**: HIGH - Linkage rules not enforced, can cause linker errors or wrong behavior

**Fix Required**:
1. Track linkage (internal/external/none) in symbol table
2. Validate consistency on redeclarations
3. Emit errors for conflicting linkage specifications

---

## HIGH: Switch Expression Type Not Checked Properly

**Location**: `analysis.rs:864-879`

**Issue**: The switch statement controlling expression is checked to be an integer type (lines 868-877), but the check happens **after** analyzing the switch body. This means case expressions are evaluated before knowing if the controlling expression is valid.

**Evidence**:
```rust:864:879:src/frontend/sema/analysis.rs
Stmt::Switch(expr, body, _) => {
    self.analyze_expr(expr);
    // C11 6.8.4.2: The controlling expression of a switch statement
    // shall have integer type.
    if let Some(ctype) = self.result.expr_types.get(&expr.id()) {
        if !ctype.is_integer() {
            let diag = crate::common::error::Diagnostic::error(
                "switch quantity is not an integer"
            ).with_span(expr.span())
             .with_note(crate::common::error::Diagnostic::note(
                format!("expression has type '{}'", ctype)
             ).with_span(expr.span()));
            self.diagnostics.borrow_mut().emit(&diag);
        }
    }
    self.analyze_stmt(body);
}
```

The body is analyzed (line 879) regardless of whether the controlling expression is valid. This is mostly harmless but conceptually wrong.

**Minor Issue**: The check should happen before analyzing the body, and if the controlling expression is invalid, the body should still be analyzed (to find other errors) but without assuming integer conversions for case labels.

**Impact**: MEDIUM - Ordering issue, minor

---

## HIGH: No Check for Case Expression Compatibility

**Location**: `analysis.rs:881-888`, case expressions not validated against switch type

**Issue**: Case expressions are analyzed (line 882, 886-887) but never validated that they are compatible with the switch controlling expression's type. Per C11 6.8.4.2p5, "The expression of each case label shall be an integer constant expression."

**Evidence**:
```rust:881:888:src/frontend/sema/analysis.rs
Stmt::Case(expr, body, _) => {
    self.analyze_expr(expr);
    self.analyze_stmt(body);
}
Stmt::CaseRange(low, high, body, _) => {
    self.analyze_expr(low);
    self.analyze_expr(high);
    self.analyze_stmt(body);
}
```

Missing validations:
1. Case expression must be an integer constant expression
2. Case value must be representable in the controlling expression's type
3. GCC range case: `low` must be <= `high`

**Test Cases**:
```c
// Test 1: Non-constant case
int x;
switch (y) {
    case x: break;  // SHOULD ERROR: case label not a constant
}

// Test 2: Out-of-range case
char c;
switch (c) {
    case 1000: break;  // SHOULD WARN: case value out of range for char
}

// Test 3: Invalid range
switch (y) {
    case 10 ... 5: break;  // SHOULD ERROR: lower bound > upper bound
}
```

**Impact**: HIGH - Invalid case expressions accepted

**Fix**: Validate case expressions are compile-time constants and check range bounds

---

## MEDIUM: Function Prototypes vs Definitions Not Reconciled

**Location**: `analysis.rs:452-461`, function declarations silently ignored if function exists

**Issue**: When a function prototype is encountered, the code checks if the function already exists in the table (line 452), and if so, **completely ignores the new declaration** (unless it's a noreturn re-declaration). This means:
1. Parameter names from later prototypes are lost
2. Stricter prototypes are not validated
3. No error if declarations have incompatible types

**Evidence**:
```rust:452:461:src/frontend/sema/analysis.rs
} else if !self.result.functions.contains_key(&init_decl.name) {
    let func_info = FunctionInfo {
        return_type: ft.return_type.clone(),
        params: ft.params.clone(),
        variadic: ft.variadic,
        is_defined: false,
        is_noreturn: false,
    };
    self.result.functions.insert(init_decl.name.clone(), func_info);
}
```

The `if !contains_key` means subsequent declarations are ignored.

**Test Case**:
```c
int foo();        // First declaration: no prototype
int foo(int x);   // Second: with prototype - IGNORED!

int main() {
    foo();        // Lowerer only sees first declaration (no params)
}
```

**Impact**: MEDIUM - Later function prototypes ignored, can cause lowering issues

**Fix**: Always validate new declarations against existing, merge information, update with more specific prototype

---

## MEDIUM: Implicit Function Declaration with Wrong Signature

**Location**: `analysis.rs:1349-1363`, implicit functions get `variadic: true`

**Issue**: When an implicit function declaration is created (C89-style call without prototype), the code sets `variadic: true` (line 1358). This is incorrect - an implicit declaration should have **unspecified** parameters, not variadic parameters. The difference matters for calling conventions.

**Evidence**:
```rust:1355:1362:src/frontend/sema/analysis.rs
let func_info = FunctionInfo {
    return_type: CType::Int, // implicit return int
    params: Vec::new(),
    variadic: true, // unknown params
    is_defined: false,
    is_noreturn: false,
};
```

Per C11 6.7.6.3p14, "An empty list in a function declarator that is part of a definition of that function specifies that the function has no parameters." But per C11 6.7.6.3p13, an identifier list declares a function with a prototype. The implicit declaration should use the **old-style** no-prototype form.

**Impact**: MEDIUM - Calling convention may be wrong for implicit functions

**Fix**: Add a separate flag `has_prototype: bool` to distinguish:
- Old-style no-prototype: `params: Vec::new(), variadic: false, has_prototype: false`
- Variadic prototype: `params: ..., variadic: true, has_prototype: true`
- Fixed prototype: `params: ..., variadic: false, has_prototype: true`

---

## MEDIUM: Enum Constant Type Promotion Inconsistent

**Location**: `analysis.rs:736-745`, enum constants get variable types

**Issue**: When registering enum constants, the code uses `enum_constant_type()` (line 738) which returns different integer types based on value range (int, unsigned int, long long, unsigned long long). However, **all enum constants in the same enum should have the same type** per C11 6.7.2.2p4 (the type is implementation-defined but fixed for the enum).

**Evidence**:
```rust:736:745:src/frontend/sema/analysis.rs
// Use insert_enum_scoped so that enum constants defined inside
// function bodies are properly removed when the scope exits.
// At global scope the scope stack is empty, so insert_enum_scoped
// behaves identically to a direct insert.
self.result.type_context.insert_enum_scoped(variant.name.clone(), self.enum_counter);
// GCC extension: enum constants that don't fit in int are promoted
let sym_ty = super::type_checker::enum_constant_type(self.enum_counter);
self.symbol_table.declare(Symbol {
    name: variant.name.clone(),
    ty: sym_ty,
    explicit_alignment: None,
});
```

Each enum constant gets an individual type based on its value. This is a **GCC extension**, but it's inconsistent with standard C which requires all constants in an enum to have the same type.

**Test Case**:
```c
enum E {
    A = 0,           // Gets type 'int'
    B = 0xFFFFFFFF   // Gets type 'unsigned int'
};
// In standard C, both should have the same type
```

**Impact**: MEDIUM - Enum semantics differ from standard C

**Note**: This may be intentional for GCC compatibility, but should be documented

---

## MEDIUM: Missing VLA Validation

**Location**: No validation for VLA restrictions

**Issue**: The semantic analyzer doesn't validate Variable-Length Array restrictions. Per C11 6.7.6.2:
- VLAs cannot have static storage duration
- VLA types cannot be members of structs
- VLA parameters have special semantics

**Test Cases That Should Fail But Likely Pass**:
```c
// Test 1: VLA with static storage
int n = 5;
static int vla[n];  // INVALID: VLA cannot be static

// Test 2: VLA in struct
struct S {
    int vla[n];  // INVALID: VLA in struct
};

// Test 3: VLA with initialization
void f(int n) {
    int vla[n] = {1, 2, 3};  // INVALID: VLA cannot have initializer
}
```

**Impact**: MEDIUM - VLA rules not enforced

**Fix**: Add VLA detection and validation in declaration analysis

---

## LOW: Function Parameter Shadowing Not Checked

**Location**: `analysis.rs:246-255`, parameters declared without checking locals

**Issue**: Function parameters are declared in the function scope (lines 246-255), but there's no check if a parameter name conflicts with another parameter name (duplicate parameters).

**Test Case That Should Fail**:
```c
void f(int x, int x) { }  // SHOULD ERROR: duplicate parameter name
```

Per C11 6.7.6.3p8, parameter names must be unique within the parameter list.

**Impact**: LOW - Duplicate parameters accepted

**Fix**: Check for duplicate parameter names before declaring in symbol table

---

## Summary of Architectural Issues

### Declaration Validation (CATASTROPHIC - Complete Absence)
1. ✗ No redeclaration type checking for variables
2. ✗ No redeclaration signature checking for functions
3. ✗ No multiple definition detection
4. ✗ No tentative definition validation
5. ✗ No linkage (static/extern) consistency checking

### Control Flow Validation (CRITICAL - Complete Absence)
6. ✗ No break/continue context validation
7. ✗ No case/default context validation
8. ✗ No duplicate case label detection
9. ✗ No goto target validation
10. ✗ No duplicate label detection

### Type Checking (HIGH - Minimal Implementation)
11. ✓ Pointer-float conversion checking (only)
12. ✗ No general type compatibility checking
13. ✗ No function definition-declaration validation
14. ✗ No initializer type validation

### Scope Management (HIGH - Partial Implementation)
15. ⚠ Enum constant shadowing broken
16. ⚠ Global vs local distinction ignored
17. ✓ Struct/union scoping works (with bugs)

### Semantic Correctness (MEDIUM)
18. ✗ No case expression validation
19. ✗ No switch expression range checking
20. ⚠ Implicit function declarations incorrect

## Recommendations for Remediation

### Phase 1 (Critical - Prevent Crashes/UB)
1. Implement redeclaration checking for variables
2. Implement function definition-declaration validation
3. Add break/continue/case/default context tracking
4. Add goto target validation
5. Fix enum shadowing bug

### Phase 2 (High Priority - Standard Compliance)
6. Add duplicate case detection
7. Add linkage validation
8. Implement full type compatibility checking
9. Add VLA validation
10. Fix global vs local handling

### Phase 3 (Medium Priority - Quality)
11. Improve diagnostic messages with "previous declaration" notes
12. Add more specific error messages
13. Implement warning levels (-Wall, -Wextra)
14. Add fix-it hints where applicable

### Testing Infrastructure Needed
1. Comprehensive negative test suite (programs that should be rejected)
2. Redeclaration test cases
3. Control flow validation test cases
4. Linkage test cases
5. GCC compatibility test cases

The semantic analyzer is currently in a **pre-alpha state** regarding correctness validation. It performs information gathering well but **fails catastrophically** at its core responsibility of rejecting invalid programs.
