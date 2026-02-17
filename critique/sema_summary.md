# Semantic Analysis Bug Summary

## Overview

This document summarizes the critical findings from the comprehensive semantic analysis critique. The semantic analyzer has **catastrophic gaps** in validation that allow fundamentally invalid C programs to compile.

---

## Severity Classification

### CATASTROPHIC (Compiler Accepts Invalid Programs)
Issues that cause the compiler to accept programs that **must** be rejected per C11 standard.

### CRITICAL (Undefined Behavior / One Definition Rule Violations)
Issues that lead to undefined behavior or violate fundamental C semantics.

### HIGH (Standards Compliance Failures)
Issues that violate C standard requirements but may not cause immediate problems.

### MEDIUM (Quality / Consistency Issues)
Issues affecting code quality, diagnostics, or edge case handling.

---

## Top 10 Most Severe Issues

### 1. **CATASTROPHIC: Zero Redeclaration Checking** 
**File**: `symbol_table.rs:45-49`

The symbol table silently overwrites symbols without any validation. This violates C11 6.7p3.

```c
int x = 5;
double x = 3.14;  // ACCEPTED - should error
```

**Impact**: Any conflicting declaration is silently accepted.

---

### 2. **CATASTROPHIC: Function Definitions Not Validated Against Declarations**
**File**: `analysis.rs:213-226`

Function definitions completely replace prior declarations without compatibility checking.

```c
int foo();
void foo() { }  // ACCEPTED - should error: conflicting return types
```

**Impact**: Definition-declaration mismatches silently accepted.

---

### 3. **CRITICAL: Multiple Function Definitions Accepted**
**File**: `analysis.rs:200-282`

No check for `is_defined` before marking as defined. ODR violated.

```c
int foo() { return 1; }
int foo() { return 2; }  // ACCEPTED - should error
```

**Impact**: One Definition Rule violated, undefined behavior.

---

### 4. **CRITICAL: Break/Continue Not Validated**
**File**: `analysis.rs:899`

Break and continue accepted anywhere, including at file scope.

```c
void f() { break; }  // ACCEPTED - should error
```

**Impact**: Invalid control flow accepted.

---

### 5. **CRITICAL: Case/Default Labels Not Validated**
**File**: `analysis.rs:881-892`

Case and default labels accepted outside switch statements.

```c
void f() {
    case 5: return;  // ACCEPTED - should error
}
```

**Impact**: Invalid switch labels accepted.

---

### 6. **CRITICAL: No Duplicate Case Detection**
**File**: `analysis.rs:881-883`

Duplicate case labels silently accepted.

```c
switch (x) {
    case 1: break;
    case 1: break;  // ACCEPTED - should error
}
```

**Impact**: Undefined behavior in switch statements.

---

### 7. **CRITICAL: Goto Targets Not Validated**
**File**: `analysis.rs:899`

Goto statements accepted without checking label existence.

```c
void f() {
    goto nowhere;  // ACCEPTED - should error
}
```

**Impact**: Jumps to nonexistent labels accepted.

---

### 8. **CRITICAL: No Duplicate Label Detection**
**File**: `analysis.rs:893`

Multiple labels with same name in function accepted.

```c
void f() {
    label: printf("1\n");
    label: printf("2\n");  // ACCEPTED - should error
}
```

**Impact**: Undefined behavior, backend compilation errors.

---

### 9. **CRITICAL: Enum Constant Shadowing Broken**
**File**: `type_context.rs:422-430`

Enum redefinitions in inner scopes leak to outer scopes.

```c
enum { X = 10 };
void f() {
    enum { X = 20 };  // Shadows
}
// X is now 20, should be 10
```

**Impact**: Wrong constant values after scope exit.

---

### 10. **HIGH: No Linkage Validation**
**File**: Throughout `analysis.rs`

Static/extern linkage conflicts not detected.

```c
static int x;
extern int x;  // ACCEPTED - should error
```

**Impact**: Linkage rules not enforced.

---

## Statistics

### By Severity
- **CATASTROPHIC**: 2 issues (redeclaration, function validation)
- **CRITICAL**: 7 issues (ODR, control flow, scoping)
- **HIGH**: 5 issues (linkage, type checking, initialization)
- **MEDIUM**: 6 issues (calling conventions, VLA, diagnostics)

### By Category
- **Declaration Validation**: 5 catastrophic/critical issues (0% implemented)
- **Control Flow Validation**: 5 critical issues (0% implemented)
- **Type Checking**: 3 high issues (10% implemented - only pointer-float)
- **Scope Management**: 2 critical issues (partial implementation with bugs)

---

## Critical Path to Minimal Correctness

To make the semantic analyzer minimally correct, implement **in this order**:

1. **Redeclaration checking** - Symbol table must validate type compatibility
2. **Function definition-declaration validation** - Prevent signature mismatches
3. **Multiple definition detection** - Enforce ODR
4. **Control flow context tracking** - Validate break/continue/case/default/goto
5. **Enum shadowing fix** - Prevent scope leakage

These 5 fixes would catch ~70% of invalid programs that currently compile.

---

## Test Coverage Gaps

The semantic analyzer has **no negative test suite**. Required test categories:

1. **Redeclaration tests** (0 tests exist)
   - Variable type conflicts
   - Function signature conflicts
   - Multiple definitions
   
2. **Control flow tests** (0 tests exist)
   - Break/continue outside loops
   - Case/default outside switch
   - Duplicate cases
   - Goto validation
   
3. **Linkage tests** (0 tests exist)
   - Static/extern conflicts
   - Multiple static definitions
   
4. **Scope tests** (0 tests exist)
   - Enum shadowing
   - Label shadowing
   - Typedef redefinition

---

## Comparison to Design Intent

From `README.md`:
> "This pass does NOT reject programs with type errors (yet); it collects information for the lowerer."

This is a **dangerous design decision** that has led to:
- Zero validation of fundamental C semantics
- Parser + lowerer doing all validation
- Invalid programs reaching codegen
- Potential for wrong code generation

**Recommendation**: The semantic analyzer must validate C semantics. The "information gathering only" philosophy should be limited to:
- Type annotations (informational)
- Const value caching (optimization)

But **must not** extend to:
- Redeclaration validation (mandatory)
- Control flow validation (mandatory)
- Scope validation (mandatory)

---

## Immediate Actions Required

1. **Add comprehensive negative test suite** - Catch regressions
2. **Implement redeclaration checking** - Most critical fix
3. **Add control flow tracking** - Prevent invalid control flow
4. **Fix enum shadowing** - Correctness bug
5. **Document semantic validation strategy** - Clarify what sema vs lowerer validates

---

## Long-term Architecture Recommendations

1. **Split semantic analyzer into phases**:
   - Phase 1: Symbol collection (current functionality)
   - Phase 2: Declaration validation (NEW)
   - Phase 3: Type checking (NEW)
   - Phase 4: Control flow validation (NEW)

2. **Create validation framework**:
   - Reusable type compatibility checker
   - Diagnostic helpers with "previous declaration" notes
   - Test harness for validation rules

3. **Clarify responsibility boundaries**:
   - Sema: C semantic validation
   - Lowerer: IR construction and optimization
   - Backend: Target-specific codegen

The current design has sema doing ~5% of validation and lowerer doing ~95%. This should be inverted.
