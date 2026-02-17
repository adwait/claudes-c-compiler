# Feature: C Preprocessor

## Overview

Implement a complete ISO C11 preprocessor (translation phases 2-4) as a text-to-text transformation pass. The preprocessor consumes raw source text and produces expanded source text with GCC-compatible line markers, ready for the lexer/parser pipeline.

## Pattern Selected

| Attribute | Value |
|-----------|-------|
| Pattern | Text-Based Preprocessor |
| Source | README specification + codebase patterns |
| Reference | `src/frontend/preprocessor/README.md` |
| Rationale | README explicitly specifies text-level processing on byte slices for performance. Matches codebase conventions: FxHashMap for fast hashing, Cow<str> for zero-copy returns, byte-level scanning. |

## Scope

### In Scope
- ISO C11 translation phases 2-4 (line splicing, comment replacement, directives/macros)
- All standard preprocessor directives: `#define`, `#undef`, `#include`, `#if`, `#ifdef`, `#ifndef`, `#elif`, `#else`, `#endif`, `#error`, `#warning`, `#line`, `#pragma`
- Macro expansion with C11 algorithm: stringification (`#`), token pasting (`##`), variadic macros (`__VA_ARGS__`)
- GCC extensions: `, ## __VA_ARGS__` comma elision, `#warning`, `#include_next`, named variadic (`args...`)
- Preprocessor operators: `defined()`, `__has_builtin()`, `__has_attribute()`, `__has_feature()`, `__has_extension()`, `__has_include()`, `__has_include_next()`
- Architecture-specific predefined macros for x86_64, aarch64, riscv64, i686
- Builtin macro definitions for `<limits.h>`, `<stdint.h>`, `<stddef.h>`, `<stdbool.h>`, `<float.h>`, `<inttypes.h>`
- GCC-compatible line markers in output (`# line "file" [flags]`)
- Pragma handling: `#pragma once`, `#pragma pack`, `#pragma weak`, `#pragma push_macro`, `#pragma pop_macro`, `#pragma GCC visibility`

### Out of Scope
- `_Pragma("...")` operator (consumed and discarded, per README limitation)
- `#embed` directive (C23, not implemented)
- Trigraph/digraph translation (not implemented per README)
- Floating-point in `#if` expressions (integer-only per C standard)

## Decomposition

```
src/frontend/preprocessor/
├── mod.rs                   # Module declaration, re-exports Preprocessor
├── pipeline.rs              # Core Preprocessor struct, preprocess(), directive dispatch
├── macro_defs.rs            # MacroDef, MacroTable, all macro expansion logic
├── conditionals.rs          # ConditionalStack, #if expression evaluation
├── expr_eval.rs             # resolve_defined_in_expr, __has_* operators
├── includes.rs              # #include resolution, guard detection, path caching
├── predefined_macros.rs     # Static tables of predefined macros, set_target()
├── pragmas.rs               # #pragma handlers, synthetic token emission
├── builtin_macros.rs        # Fallback macros for <limits.h>, <stdint.h>, etc.
├── text_processing.rs       # Line splicing, comment stripping, LineMap
└── utils.rs                 # Character classification, bytes_to_str, literal skipping
```

## Dependency Graph

```
utils.rs (no deps)
    │
    ├──> text_processing.rs
    │
    └──> macro_defs.rs ──────────────────┬───────────────────┐
              │                          │                   │
              ├──> conditionals.rs       │                   │
              │         │                │                   │
              │         └──> expr_eval.rs                    │
              │                                              │
              ├──> builtin_macros.rs ──> predefined_macros.rs
              │                                              │
              ├──> includes.rs <─────────────────────────────┘
              │
              └──> pragmas.rs
                      │
                      v
              pipeline.rs (integrates all) ──> mod.rs (re-exports)
```

## High-Level Specification

**Acceptance Criteria:**

1. Given C source with `\` continuation lines, when preprocessed, then lines are joined correctly
   - Example: `#define FOO \\\n  bar` joins to `#define FOO   bar`
2. Given `/* comment */` or `// comment`, when preprocessed, then comments are replaced/stripped
   - Block comments: replaced with single space (C11 5.1.1.2 phase 3)
   - Line comments: stripped entirely
3. Given `#define X 42` and usage of `X`, when preprocessed, then `X` expands to `42`
4. Given `#define F(a,b) a+b` and `F(1,2)`, when preprocessed, then expands to `1+2`
5. Given `#` stringification and `##` pasting operators, when preprocessed, then operators work per C11 6.10.3
   - `#param` produces `"param_value"` with proper escaping
   - `a ## b` concatenates tokens
6. Given `#ifdef`/`#if`/`#elif`/`#else`/`#endif`, when preprocessed, then conditional blocks selected correctly
7. Given `#include "file"` or `<file>`, when preprocessed, then file content included with GCC search order
8. Given include guards or `#pragma once`, when file re-included, then content not duplicated
9. Given predefined macros (`__GNUC__`, `__LP64__`), when preprocessed, then correct values emitted
10. Given `#pragma pack/weak/visibility`, when preprocessed, then synthetic tokens or side-channel data produced
11. Output contains GCC-compatible line markers (`# line "file" [flags]`)
12. `#error`/`#warning` directives produce diagnostics with file:line:col location

**Examples:**

Success cases:
- Input: `#define MAX(a,b) ((a)>(b)?(a):(b))\nint x = MAX(1,2);`
- Output: `\nint x = ((1)>(2)?(1):(2));` (with line marker)

- Input: `#ifdef FOO\nyes\n#else\nno\n#endif` (FOO undefined)
- Output: `\n\nno\n` (preserves line count)

Failure cases:
- Input: `#error "Build failed"`
- Output: Error diagnostic with message "Build failed" and source location

- Input: `#include "nonexistent.h"`
- Output: Error diagnostic with message "cannot find include file"

## Flow Pseudocode

```
FEATURE FLOW: preprocess(source: &str) -> String
================================================

ENTRY: Preprocessor::preprocess
INPUT: source: &str (raw C source text)
OUTPUT: String (expanded source with line markers)

FLOW:
─────

1. PHASE 2: LINE SPLICING
   │
   ├─► joined = join_continued_lines(source)
   │   # pf:ensures:text_processing.backslash_newline_removed
   │
   └─► Returns Cow<str> (borrowed if no backslash-newline found)

2. PHASE 3: COMMENT REPLACEMENT
   │
   ├─► (stripped, line_map) = strip_block_comments(joined)
   │   # pf:ensures:text_processing.block_comments_replaced_with_space
   │   # pf:ensures:text_processing.line_map_correct
   │
   └─► strip_line_comments handled per-line in step 4

3. EMIT INITIAL LINE MARKER
   │
   └─► output.push_str(&format!("# 1 \"{}\"\n", filename))
       # pf:ensures:pipeline.initial_line_marker

4. PER-LINE PROCESSING LOOP
   │
   FOR each line in stripped.lines():
   │
   ├─► IF line starts with '#' (directive):
   │   │
   │   ├─► process_directive(line)
   │   │   # pf:ensures:pipeline.directive_handled
   │   │
   │   └─► Handles: define, undef, include, if, ifdef, ifndef,
   │       elif, else, endif, error, warning, line, pragma
   │
   ├─► ELIF conditional_stack.is_active():
   │   │
   │   ├─► Check for pending multi-line macro args
   │   │   # pf:requires:pipeline.paren_balance_tracked
   │   │
   │   ├─► expanded = expand_line(line, &mut expanding_set)
   │   │   # pf:ensures:macro_defs.all_macros_expanded
   │   │
   │   └─► output.push_str(&expanded)
   │       output.push('\n')
   │
   └─► ELSE (inactive conditional):
       │
       └─► output.push('\n')  // preserve line count
           # pf:ensures:pipeline.line_count_preserved

5. STRIP INTERNAL MARKERS
   │
   └─► output = strip_markers(output)
       # pf:ensures:pipeline.no_internal_markers_in_output
       # Removes: 0x01 (blue-paint), 0x02/0x03 (paste-protection)

6. RETURN output
   # pf:ensures:feature.preprocessor
   # pf:ensures:pipeline.valid_c_source_output

ERROR PATHS:
────────────
• #error directive → Add to errors[], continue processing
• Missing #include → Add to errors[], continue with empty expansion
• Unbalanced #if/#endif → Add to errors[], attempt recovery
• Macro recursion depth exceeded → Add warning, stop expansion
```

## Key Functions

### expand_function_macro (Tier 2: Complex, Security-Critical)

```
FUNCTION: expand_function_macro
PURPOSE: Implement C11 6.10.3 function-like macro expansion
COMPLEXITY: Multiple phases, recursive calls, special operators
═══════════════════════════════════════════════════════════════

function expand_function_macro(
    mac: &MacroDef,
    args_raw: Vec<&str>,
    expanding: &mut FxHashSet<String>
) -> String:
    # pf:requires:macro_defs.is_function_like
    # pf:requires:macro_defs.arg_count_matches_or_variadic
    # pf:never:macro_defs.expand_blue_painted_macro

    ───────────────────────────────────────────────────────
    STEP 1: Build expanded args (prescan) and raw args map
    ───────────────────────────────────────────────────────

    expanded_args = []
    FOR i, arg in args_raw:
        IF param used with # or ## in body:
            expanded_args[i] = arg  // use raw
        ELSE:
            expanded_args[i] = expand_text(arg, expanding)
        # pf:ensures:macro_defs.args_prescanned

    ───────────────────────────────────────────────────────
    STEP 2: Handle stringification and token pasting
    ───────────────────────────────────────────────────────

    body = handle_stringify_and_paste(mac.body, args_raw, mac.params)
    # pf:ensures:macro_defs.stringify_correct
    # pf:ensures:macro_defs.paste_correct

    ───────────────────────────────────────────────────────
    STEP 3: Substitute parameters with expanded args
    ───────────────────────────────────────────────────────

    substituted = substitute_params(body, mac.params, expanded_args)
    # pf:ensures:macro_defs.params_substituted

    ───────────────────────────────────────────────────────
    STEP 4: Rescan with blue-paint prevention
    ───────────────────────────────────────────────────────

    expanding.insert(mac.name.clone())
    result = expand_text(substituted, expanding)
    expanding.remove(&mac.name)
    # pf:ensures:macro_defs.no_infinite_recursion
    # pf:ensures:macro_defs.blue_painted_names_preserved

    ───────────────────────────────────────────────────────
    STEP 5: Anti-paste guard insertion
    ───────────────────────────────────────────────────────

    result = insert_anti_paste_spaces(result)
    # pf:ensures:macro_defs.no_accidental_token_paste
    # Example: prevents // forming from / and /

    RETURN result
```

### eval_const_expr (Tier 2: Complex Algorithm)

```
FUNCTION: eval_const_expr
PURPOSE: Evaluate #if constant expression using recursive descent
COMPLEXITY: Full C expression grammar subset, operator precedence
═══════════════════════════════════════════════════════════════

function eval_const_expr(tokens: &[Token]) -> i64:
    # pf:requires:conditionals.tokens_preprocessed
    # pf:never:conditionals.floating_point_in_expr

    Parser state: pos = 0, tokens = tokens

    ───────────────────────────────────────────────────────
    GRAMMAR: expr → ternary
             ternary → logical_or ('?' expr ':' ternary)?
             logical_or → logical_and ('||' logical_and)*
             logical_and → bitwise_or ('&&' bitwise_or)*
             bitwise_or → bitwise_xor ('|' bitwise_xor)*
             bitwise_xor → bitwise_and ('^' bitwise_and)*
             bitwise_and → equality ('&' equality)*
             equality → relational (('=='|'!=') relational)*
             relational → shift (('<'|'>'|'<='|'>=') shift)*
             shift → additive (('<<'|'>>') additive)*
             additive → multiplicative (('+'|'-') multiplicative)*
             multiplicative → unary (('*'|'/'|'%') unary)*
             unary → ('!'|'~'|'+'|'-')? primary
             primary → number | char | '(' expr ')' | defined
    ───────────────────────────────────────────────────────

    RETURN parse_ternary()
    # pf:ensures:conditionals.correct_precedence
    # pf:ensures:conditionals.correct_associativity

    ───────────────────────────────────────────────────────
    NUMBER PARSING
    ───────────────────────────────────────────────────────

    function parse_number(text: &str) -> (i64, bool):
        // Parse decimal, hex (0x), octal (0) with U/L/LL suffixes
        // Returns (value, is_unsigned)
        # pf:ensures:conditionals.suffix_respected
        # pf:ensures:conditionals.hex_octal_unsigned_promotion

    ───────────────────────────────────────────────────────
    CHARACTER LITERAL PARSING
    ───────────────────────────────────────────────────────

    function parse_char(text: &str) -> i64:
        // Parse 'x', '\n', '\x20', '\012', etc.
        # pf:ensures:conditionals.escape_sequences_handled
```

### resolve_include (Tier 2: GCC Search Order)

```
FUNCTION: resolve_include
PURPOSE: Find include file using GCC-compatible search order
COMPLEXITY: Multiple search paths, quoted vs system, caching
═══════════════════════════════════════════════════════════════

function resolve_include(
    path: &str,
    is_system: bool,
    current_file: &str
) -> Option<PathBuf>:
    # pf:requires:includes.path_not_empty
    # pf:never:includes.resolve_symlinks (use make_absolute instead)

    ───────────────────────────────────────────────────────
    CHECK CACHE FIRST
    ───────────────────────────────────────────────────────

    cache_key = (path, is_system, current_dir)
    IF cache.contains(cache_key):
        RETURN cache[cache_key]
    # pf:ensures:includes.cache_hit_fast_path

    ───────────────────────────────────────────────────────
    SEARCH ORDER FOR QUOTED INCLUDES (#include "file")
    ───────────────────────────────────────────────────────

    IF NOT is_system:
        1. current_file.parent_dir()
        2. original_source.parent_dir()
        3. quote_include_paths (-iquote)
    # pf:ensures:includes.quoted_search_order

    ───────────────────────────────────────────────────────
    COMMON SEARCH ORDER (both quoted and system)
    ───────────────────────────────────────────────────────

    4. include_paths (-I)
    5. system_include_paths (-isystem)
    6. default_system_paths (bundled headers, /usr/include, GCC internal)
    7. after_include_paths (-idirafter)
    # pf:ensures:includes.system_search_order

    ───────────────────────────────────────────────────────
    CACHE AND RETURN
    ───────────────────────────────────────────────────────

    cache.insert(cache_key, result)
    RETURN result
    # pf:ensures:includes.result_cached
```

## Supporting Functions

| Function | File | Purpose | Key Specs |
|----------|------|---------|-----------|
| `is_ident_start` | utils.rs | Check if byte starts identifier | `[a-zA-Z_]` |
| `is_ident_cont` | utils.rs | Check if byte continues identifier | `[a-zA-Z0-9_$]` ($ when not asm_mode) |
| `bytes_to_str` | utils.rs | Unchecked UTF-8 for ASCII idents | NEVER on non-ASCII |
| `skip_string_literal` | utils.rs | Skip `"..."` with escapes | Handle `\\`, `\"` |
| `skip_char_literal` | utils.rs | Skip `'...'` with escapes | Handle `\\`, `\'` |
| `join_continued_lines` | text_processing.rs | Remove backslash-newline | Cow::Borrowed if no `\\\n` |
| `strip_block_comments` | text_processing.rs | Replace `/* */` with space | Returns LineMap |
| `strip_line_comment` | text_processing.rs | Remove `// ...` | Handle in strings |
| `has_unbalanced_parens` | text_processing.rs | Check paren balance | For multi-line args |
| `split_first_word` | text_processing.rs | Split directive name | `(` is word boundary |
| `expand_text` | macro_defs.rs | Expand all macros in text | Recursive, blue-paint |
| `expand_identifier` | macro_defs.rs | Expand single identifier | Handle `__LINE__`, `__COUNTER__` |
| `parse_macro_args` | macro_defs.rs | Collect balanced args | Handle nested parens |
| `handle_stringify_and_paste` | macro_defs.rs | Process `#` and `##` | Use raw args |
| `substitute_params` | macro_defs.rs | Replace params in body | Paste protection |
| `would_paste_tokens` | macro_defs.rs | Check accidental paste | `++`, `--`, `//`, etc. |
| `ConditionalStack::push` | conditionals.rs | Enter #if/#ifdef | Track parent active |
| `ConditionalStack::flip` | conditionals.rs | Process #elif/#else | Track any_taken |
| `ConditionalStack::pop` | conditionals.rs | Process #endif | Check balance |
| `resolve_defined_in_expr` | expr_eval.rs | Replace defined() | Handle `__has_*` |
| `replace_remaining_idents_with_zero` | expr_eval.rs | Undefined → 0 | Per C standard |
| `detect_include_guard` | includes.rs | Find `#ifndef GUARD` pattern | Conservative |
| `make_absolute` | includes.rs | Absolute without canonicalize | Preserve symlinks |
| `define_predefined_macros` | predefined_macros.rs | Add all predefs | ~200 macros |
| `set_target` | predefined_macros.rs | Switch arch macros | x86_64/aarch64/etc |
| `handle_pragma` | pragmas.rs | Dispatch pragma | Returns synthetic tokens |
| `define_limits_macros` | builtin_macros.rs | `<limits.h>` fallbacks | INT_MAX, etc. |
| `define_stdint_macros` | builtin_macros.rs | `<stdint.h>` fallbacks | INT64_MAX, etc. |

## Implementation Order

| Order | Module | Dependencies | Checkpoint |
|-------|--------|--------------|------------|
| 1 | utils.rs | None | Unit tests for char classification |
| 2 | text_processing.rs | utils | Test line splicing, comment strip |
| 3 | macro_defs.rs | utils | Test object macro expansion |
| 4 | conditionals.rs | macro_defs | Test #if/#else/#endif |
| 5 | expr_eval.rs | macro_defs | Test defined(), __has_* |
| 6 | builtin_macros.rs | macro_defs | Test limits/stdint macros |
| 7 | predefined_macros.rs | macro_defs, builtin | Test __GNUC__, __LP64__ |
| 8 | includes.rs | utils, macro_defs | Test search order |
| 9 | pragmas.rs | macro_defs | Test pack/weak/visibility |
| 10 | pipeline.rs | All above | Integration tests |
| 11 | mod.rs | pipeline | Verify exports |

## Verification Checkpoints

### CP1: After utils.rs
- [ ] `is_ident_start` returns true for `[a-zA-Z_]`, false otherwise
- [ ] `is_ident_cont` returns true for `[a-zA-Z0-9_$]` ($ when !asm_mode)
- [ ] `bytes_to_str` works for ASCII, panics for non-ASCII (debug)

### CP2: After text_processing.rs
- [ ] `join_continued_lines("a\\\nb")` returns `"ab"`
- [ ] `join_continued_lines("no continuation")` returns borrowed Cow
- [ ] `strip_block_comments("a /* b */ c")` returns `"a   c"` with LineMap
- [ ] Block comments spanning lines produce correct LineMap

### CP3: After macro_defs.rs
- [ ] Object macro: `#define X 42` expands `X` to `42`
- [ ] Function macro: `#define F(a) a` expands `F(1)` to `1`
- [ ] Variadic: `#define V(...) __VA_ARGS__` works
- [ ] Stringify: `#define S(x) #x` produces quoted string
- [ ] Paste: `#define P(a,b) a##b` concatenates
- [ ] Blue-paint prevents recursive expansion

### CP4: After conditionals.rs
- [ ] `#if 1` activates, `#if 0` deactivates
- [ ] `#ifdef DEFINED` when defined activates
- [ ] `#ifndef UNDEFINED` when undefined activates
- [ ] `#elif` switches correctly
- [ ] Nested conditionals work
- [ ] Expression evaluation: `1+2*3` = 7, `1||0` = 1

### CP5: After expr_eval.rs
- [ ] `defined(X)` returns 1 if X defined, 0 otherwise
- [ ] `__has_builtin(__builtin_va_start)` returns 1
- [ ] `__has_include(<stdio.h>)` returns 1 if exists
- [ ] Unknown identifiers replaced with 0

### CP6: After builtin_macros.rs
- [ ] `INT_MAX` expands to correct value
- [ ] `INT64_C(x)` produces `x##LL`

### CP7: After predefined_macros.rs
- [ ] `__GNUC__` defined as 14
- [ ] `__x86_64__` defined for x86_64 target
- [ ] `__aarch64__` defined for aarch64 target
- [ ] `__LP64__` defined for 64-bit targets

### CP8: After includes.rs
- [ ] Quoted includes search current dir first
- [ ] System includes skip current dir
- [ ] Include guards prevent re-inclusion
- [ ] `#pragma once` prevents re-inclusion
- [ ] Depth limit (200) enforced

### CP9: After pragmas.rs
- [ ] `#pragma once` marks file
- [ ] `#pragma pack(4)` emits `__ccc_pack_set_4 ;`
- [ ] `#pragma weak sym` adds to weak_pragmas
- [ ] Unrecognized pragmas silently ignored

### CP10: After pipeline.rs
- [ ] Full preprocessing produces valid output
- [ ] Line markers at include boundaries
- [ ] Error/warning diagnostics collected
- [ ] Multi-line macro arguments work
- [ ] Integration with driver.rs

### CP-Final: System Integration
- [ ] Preprocessor integrates with existing Driver
- [ ] Output parses correctly by Lexer
- [ ] Real-world headers preprocess correctly

## Decisions Made

| Question | Decision | Rationale |
|----------|----------|-----------|
| Token vs text-based? | Text-based | README specifies for simplicity and GCC compat |
| Hash algorithm? | FxHash | Codebase already uses FxHashMap |
| Marker bytes? | 0x01, 0x02, 0x03 | Cannot appear in valid C source |
| `__LINE__` storage? | Cell<usize> in MacroTable | Avoid per-line allocation |
| Include guard detection | Conservative pattern match | Match GCC/Clang behavior |
| Error recovery | Continue processing | Collect all errors, match GCC |

## Failure Modes

| Failure | Response | Recovery |
|---------|----------|----------|
| `#error` directive | Add to errors[] with location | Continue processing |
| Missing `#include` | Add to errors[], emit empty | Continue processing |
| Unbalanced `#if`/`#endif` | Add to errors[] | Pop/ignore as needed |
| Recursive macro depth | Add warning | Stop expanding, use text |
| Invalid `#if` expression | Treat as 0 | Continue with inactive |
| File read error | Add to errors[] | Return empty content |
| UTF-8 decode error | Use lossy conversion | Preserve functionality |
