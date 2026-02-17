# Symbol Table Critique

Critique of `src/common/symbol_table.rs` and its dependent code. Issues are ordered by severity.

---

## Critical Issues

### 1. Unsafe `pop_scope()` Implementation

**Location:** `src/common/symbol_table.rs` lines 41–43

`pop_scope()` can pop the global scope, leaving `scopes` empty:

- After popping all scopes, `lookup()` and `declare()` continue to run but behave incorrectly.
- `declare()` silently does nothing when `scopes` is empty (no panic, no error).
- There is no enforcement of the invariant “at least one (global) scope always exists.”

**Failure scenario:**

```rust
let mut st = SymbolTable::new();  // 1 scope
st.push_scope();                  // 2 scopes
st.pop_scope();                   // 1 scope (OK)
st.pop_scope();                   // 0 scopes (BROKEN)
st.declare(symbol);               // Silently does nothing
```

**Contrast:** `TypeContext::pop_scope()` in `src/frontend/sema/type_context.rs` uses `if let Some(frame) = ...` before applying the undo logic; the symbol table should enforce a similar invariant (e.g. never pop below one scope, or return a Result).

---

### 2. Missing Redeclaration / Shadowing Detection

**Location:** `src/common/symbol_table.rs` lines 45–48

`declare()` uses `HashMap::insert`, which overwrites any existing symbol with the same name in the current scope:

- No distinction between valid shadowing (inner scope hiding outer) and invalid redeclaration (same name twice in the same scope).
- C requires diagnostics for redeclarations in the same scope (e.g. `int x; int x;` is invalid).
- The semantic analyzer in `src/frontend/sema/analysis.rs` never checks for duplicate declarations before calling `declare()` (see e.g. lines 234–238, 501–505).

**Example of undetected error:**

```c
void f() {
    int x;
    int x;  /* Should be an error; currently accepted silently */
}
```

---

### 3. No Scope Underflow Protection

Related to issue 1: there is no guarantee that the global scope is never popped. The design should enforce `scopes.len() >= 1` (e.g. via assertion in `pop_scope()` or by returning an error when popping the last scope).

---

## Design Issues

### 4. Asymmetry with TypeContext

The symbol table and `TypeContext` both implement scoped storage but use different strategies:

| Aspect           | SymbolTable              | TypeContext                    |
|-----------------|---------------------------|--------------------------------|
| Strategy        | Clone-on-push (per scope) | Undo-log (per scope)          |
| Scope pop safety| Unsafe                    | Safe (Option check)            |
| Shadowing       | Not tracked               | Tracked and restored on pop   |
| Memory          | Copies all symbols        | O(changes) per scope          |

`TypeContext` (see `TypeScopeFrame` in `src/frontend/sema/type_context.rs`) records both added keys and shadowed key–value pairs and restores them on pop. The symbol table could adopt a similar undo-log to get O(changes) cost instead of O(total symbols) per scope.

---

### 5. Incomplete Symbol Information

**Location:** `src/common/symbol_table.rs` lines 5–12

`Symbol` only has `name`, `ty`, and `explicit_alignment`. Missing attributes that would help sema and diagnostics:

- Storage class (auto, static, extern, register)
- Function vs variable
- Source span for error reporting
- Declared vs defined
- Linkage (internal, external, none)

---

### 6. No Lookup-in-Current-Scope Method

Only `lookup(name)` exists, which searches innermost to outermost scope. There is no way to query “is this name declared in the current scope only?”, which is needed for correct redeclaration checking.

Suggested additions:

- `lookup_current_scope(&self, name: &str) -> Option<&Symbol>`
- Keep existing `lookup(&self, name: &str) -> Option<&Symbol>` for full resolution.

---

## Documentation Issues

### 7. Sparse Documentation

The module has minimal comments (e.g. one line for `Symbol`, one for `Scope`, one for `SymbolTable`). Missing:

- What happens if too many scopes are popped?
- What happens when the same name is declared twice in one scope?
- Expected lifecycle (when to push/pop, who owns the table)?
- Thread-safety (or lack thereof).
- Performance characteristics.

Contrast with `src/frontend/sema/type_context.rs`, which documents design, patterns, and rationale at module level.

---

## Minor Issues

### 8. String Cloning in `declare()`

**Location:** `src/common/symbol_table.rs` line 47

```rust
scope.symbols.insert(symbol.name.clone(), symbol);
```

The symbol name is cloned even though `symbol` is moved. This can be avoided by using the name from the moved `symbol` (e.g. `scope.symbols.insert(symbol.name, symbol)` if the key type allows it, or by taking ownership in the API so no extra clone is needed).

---

### 9. Missing Helper Methods

No convenience methods for common operations, e.g.:

- `is_declared(&self, name: &str) -> bool`
- `scope_depth(&self) -> usize`
- Iterator over symbols in current scope (if needed for tooling or diagnostics)

---

## Summary

| #   | Category     | Issue                                      |
|-----|--------------|--------------------------------------------|
| 1   | Critical     | Unsafe `pop_scope()` can empty scope stack |
| 2   | Critical     | No redeclaration / shadowing detection      |
| 3   | Critical     | No scope underflow protection              |
| 4   | Design       | Asymmetry with TypeContext (no undo-log)    |
| 5   | Design       | Incomplete `Symbol` information            |
| 6   | Design       | No lookup-in-current-scope method          |
| 7   | Documentation| Sparse module documentation                |
| 8   | Minor        | Redundant clone in `declare()`              |
| 9   | Minor        | Missing helper methods                     |

---

## References

- Symbol table: `src/common/symbol_table.rs`
- Sema usage: `src/frontend/sema/analysis.rs` (declare, push_scope, pop_scope, lookup)
- Type checker: `src/frontend/sema/type_checker.rs` (lookup)
- Const eval: `src/frontend/sema/const_eval.rs` (lookup)
- TypeContext scope design: `src/frontend/sema/type_context.rs` (TypeScopeFrame, push_scope, pop_scope)
- Sema design overview: `src/frontend/sema/README.md`
