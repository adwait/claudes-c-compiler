# Preprocessor Implementation Status vs. rerun/preprocess.md Critique

This document tracks which issues from `rerun/preprocess.md` are addressed by the current preprocessor implementation in `src/frontend/preprocessor/`.

**Date:** 2026-02-16  
**Implementation:** Fresh implementation based on README.md and .opencode/plans/preprocessor.spec.yaml

---

## Issue Status Summary

| # | Issue | Status | Notes |
|---|-------|--------|-------|
| 1 | Wrong line numbers after multi-line block comment | ❌ Not Fixed | LineMap built but not used |
| 2 | Unbalanced-parens ignores block comments | ❌ Not Fixed | Only skips line comments and literals |
| 3 | `#warning` doesn't expand macros | ❌ Not Fixed | Uses rest directly without expansion |
| 4 | Octal 08/09 accepted in `#if` | ✅ Likely Fixed | Parser checks `0-7` only |
| 5 | `#include_next` can return same file | ❌ Not Implemented | Parameter ignored, no logic |
| 6 | Include guard + continuation lines | ❌ Not Fixed | No line joining before detection |
| 7 | Edge cases (various) | ⚠️ Mixed | Some addressed, some not |

**Total:** 1/7 fixed, 5/7 not fixed, 1/7 mixed

---

## Detailed Analysis

### 1. ❌ Wrong line numbers after multi-line block comment

**Location:** `src/frontend/preprocessor/text_processing.rs` - `strip_block_comments()`

**Critique says:** After consuming a block comment, `current_output_line_src` is never updated, so subsequent line_map entries use stale source line numbers.

**Current implementation (lines 38-119):**
- Tracks `orig_line` (source line) and `out_line` (output line)
- Builds `LineMap::output_to_orig` vector
- BUT: LineMap is returned but **never used** by the rest of the preprocessor
- `preprocess()` in `pipeline.rs` line 234 discards the LineMap: `let (stripped, _line_map) = strip_block_comments(...)`

**Impact:** Line numbers in diagnostics and `__LINE__` may be wrong after multi-line comments.

**Fix needed:** Either use the LineMap throughout preprocessing, or update line tracking when leaving block comments as the critique suggests.

---

### 2. ❌ Unbalanced-parens check ignores block comments

**Location:** `src/frontend/preprocessor/text_processing.rs` - `has_unbalanced_parens()`

**Critique says:** Function only skips line comments (`//`) and string/char literals, not block comments (`/* ... */`). Lines like `foo( /* ( */` cause incorrect paren counting.

**Current implementation (lines 151-175):**
```rust
while i < bytes.len() {
    if bytes[i] == b'"' {
        i = skip_string_literal(bytes, i);
        continue;
    }
    if bytes[i] == b'\'' {
        i = skip_char_literal(bytes, i);
        continue;
    }
    if bytes[i] == b'(' {
        depth += 1;
    } else if bytes[i] == b')' {
        depth -= 1;
    }
    i += 1;
}
```

**Missing:** No check for `b'/' && bytes[i+1] == b'*'` to skip block comments.

**Impact:** Macro calls with block comments and parens on the same line can trigger incorrect multi-line accumulation.

**Fix needed:** Add block comment detection before the paren counting, similar to the loops in other text processing functions.

---

### 3. ❌ `#warning` doesn't expand macros

**Location:** `src/frontend/preprocessor/pipeline.rs` - `process_directive()`

**Critique says:** `#error` expands macros via `expand_line_reuse()`, but `#warning` uses `rest` directly.

**Current implementation (lines 344-353):**
```rust
"warning" => {
    if active {
        let msg = rest.trim().trim_matches('"');
        self.warnings.push(PreprocessorDiagnostic {
            file: self.filename.clone(),
            line: self.line,
            col: 1,
            message: msg.to_string(),
        });
    }
}
```

**Missing:** No `expand_text()` call on `rest` before pushing to warnings.

**Comparison with `#error` (lines 335-343):**
```rust
"error" => {
    if active {
        let msg = rest.trim();
        let msg = msg.trim_matches('"');
        self.errors.push(PreprocessorDiagnostic { ... });
    }
}
```

**Note:** Actually, the current `#error` implementation ALSO doesn't expand macros! Both are broken.

**Impact:** Macros in `#warning FOO` (where FOO is defined) won't be expanded in the diagnostic message.

**Fix needed:** Expand `rest` with `expand_text()` before extracting the message for both `#error` and `#warning`.

---

### 4. ✅ Octal 08/09 likely fixed

**Location:** `src/frontend/preprocessor/conditionals.rs` - `tokenize_const_expr()` and `skip_number()`

**Critique says:** Octal parsing uses `is_ascii_digit()` which accepts 8-9, should only accept 0-7.

**Current implementation (lines 178-184 in `skip_number`):**
```rust
if bytes[*i] == b'0' {
    *i += 1;
    while *i < bytes.len() && (bytes[*i] >= b'0' && bytes[*i] <= b'7') {
        *i += 1;
    }
    // suffix parsing...
}
```

**Analysis:** The octal branch correctly checks `bytes[*i] >= b'0' && bytes[*i] <= b'7'`, not `is_ascii_digit()`.

**Status:** Appears to be correctly implemented. Octal literals will reject 8 and 9.

---

### 5. ❌ `#include_next` not implemented

**Location:** `src/frontend/preprocessor/pipeline.rs` - `process_include()`

**Critique says:** After finding current file, should return the next path where header exists, ensuring it's different from current file.

**Current implementation (line 430):**
```rust
fn process_include(&mut self, rest: &str, _include_next: bool) {
    // ... parameter is ignored, no special logic
}
```

**Missing:** 
- No logic to find current file in search paths
- No logic to start search from the next path
- No check that resolved path differs from current

**Impact:** `#include_next` behaves like regular `#include`, can cause infinite loops or wrong header selection.

**Fix needed:** Implement the GCC `#include_next` algorithm:
1. Find which search path contains the current file
2. Start search from the next path in the list
3. Verify resolved file differs from current file (by canonical path)

---

### 6. ❌ Include guard detection doesn't handle continuations

**Location:** `src/frontend/preprocessor/includes.rs` - `detect_include_guard()`

**Critique says:** Backslash continuations in `#ifndef` or `#define` lines aren't joined, so guards split across lines are mis-detected.

**Current implementation (lines 16-54):**
```rust
pub fn detect_include_guard(source: &str) -> Option<String> {
    let lines: Vec<&str> = source.lines().collect();
    // ... processes lines directly without joining continuations
    let first = lines[i].trim();
    if !first.starts_with("#ifndef ") {
        return None;
    }
    let guard = first["#ifndef ".len()..].trim().split_ascii_whitespace().next()?.to_string();
}
```

**Missing:** No call to `join_continued_lines()` before splitting into lines for analysis.

**Impact:** Guards like:
```c
#ifndef FOO \
BAR
#define FOO BAR
```
Would be detected as guard `FOO` instead of `FOOBAR`, causing incorrect re-inclusion behavior.

**Fix needed:** Apply line continuation joining (same as main preprocessing pipeline) before scanning for guard pattern.

---

### 7. ⚠️ Edge cases - Mixed status

#### Character literals in `#if` - ✅ Implemented
- `parse_char_literal()` in conditionals.rs (lines 216-253) handles escape sequences
- Multi-character literals use first byte (implementation-defined, matches common behavior)

#### GNU linemarker flags - ❌ Not parsed
- `process_directive()` doesn't parse flags after filename in `# line "file" flags`
- Only line number and filename are extracted
- Flags like `1` (entering include) or `2` (returning) are ignored
- **Impact:** Include chain tracking may be incomplete

#### `#pragma push_macro` for builtins - ❌ Broken
- Lines 67-79 in `pragmas.rs`:
```rust
"push_macro" => {
    if let Some(name) = parse_quoted_macro_name(rest) {
        if let Some(def) = state.macro_table.macros.get(&name) {
            let _body = def.body.clone();
            state.macro_table.macros.insert(format!("__ccc_saved_{}", name), def.clone());
        }
    }
}
```
- `__LINE__`, `__COUNTER__`, `__FILE__`, `__BASE_FILE__` are NOT in `macros` map (they're Cell fields or special-cased)
- Push saves nothing, pop does nothing
- **Impact:** Pushing/popping these builtins has no effect

#### `#line` with no number - ⚠️ Silently ignored
- Lines 354-363 in `pipeline.rs`:
```rust
"line" => {
    if active {
        let parts: Vec<&str> = rest.split_ascii_whitespace().collect();
        if let Some(n) = parts.first() {
            if let Ok(num) = n.parse::<usize>() {
                self.line = num;
                self.macro_table.set_line(num);
            }
        }
    }
}
```
- If `parts.first()` is `None` or parse fails, directive is silently ignored
- GCC would warn
- **Impact:** Minor - malformed `#line` directives have no effect

---

## Recommendations

### High Priority (breaks common code)
1. **Fix `#warning` macro expansion** - Also fix `#error` which has the same bug
2. **Fix block comments in `has_unbalanced_parens()`** - Common pattern in macros
3. **Fix line number tracking after block comments** - Affects all diagnostics

### Medium Priority (uncommon but important)
4. **Implement `#include_next`** - Required for some system headers (glibc, etc.)
5. **Fix include guard continuation detection** - Rare but valid pattern

### Low Priority (edge cases)
6. **Parse linemarker flags** - Improves include chain diagnostics
7. **Fix `#pragma push_macro` for builtins** - Very rare usage
8. **Warn on malformed `#line`** - Minor quality improvement

---

## Testing Recommendations

To verify fixes, add tests for:

1. **Multi-line block comment:**
   ```c
   /* line 1
      line 2 */
   #error "test"  // Should report line 3, not line 1
   ```

2. **Block comment + parens:**
   ```c
   #define MACRO(a, b) a + b
   MACRO( /* comment ( */ 1, 2)  // Should expand correctly
   ```

3. **`#warning` with macro:**
   ```c
   #define VER 42
   #warning VER  // Should show "42" not "VER"
   ```

4. **`#include_next`:**
   - Create two files with same name in different search paths
   - Verify second file includes via `#include_next`, not first

5. **Include guard with continuation:**
   ```c
   #ifndef GUARD_\
   NAME
   #define GUARD_NAME
   #endif
   ```

---

## Conclusion

The current preprocessor implementation is a solid foundation based on the spec, but **does not address the specific bugs** documented in `rerun/preprocess.md`. Most issues (5 of 7) remain unfixed and would require targeted patches to the indicated files.

The implementation prioritized completeness of features over correctness of edge cases, which is a reasonable first step. The next phase should address these bugs systematically, starting with the high-priority items that affect common code patterns.
