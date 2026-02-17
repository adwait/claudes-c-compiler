# Preprocessor critique: issues by when they cause a problem

Issues are ordered from "hits as soon as you use feature X" to "only in rare or edge cases."

---

## 1. Wrong line numbers after a multi-line block comment (immediate)

**Where:** `text_processing.rs` — `strip_block_comments()`.

**What:** Inside the block-comment branch (after the `while` that consumes `/* ... */`), `src_line` is updated for each newline in the comment, but `current_output_line_src` is **never** set to `src_line` when leaving the comment. So the next time a newline is emitted, `line_map.push(current_output_line_src)` uses a stale value (e.g. still 0).

**When it shows up:** As soon as the source contains a multi-line block comment (e.g. `/* line1 \n line2 \n */`). All subsequent `line_map` entries and therefore `__LINE__` and diagnostics (e.g. `#error`, `#include` errors) can point to the wrong source line.

**Fix:** After the block-comment `while` loop (around line 153), when `has_multiline_block_comment` is set or when the comment spanned lines, set `current_output_line_src = src_line` so the next emitted line gets the correct source line.

---

## 2. Unbalanced-parens check ignores block comments (first line with comment + parens)

**Where:** `text_processing.rs` — `has_unbalanced_parens()`.

**What:** The function only skips line comments (`//`) and string/char literals. It does **not** skip block comments (`/* ... */`). So a line like:

```c
foo( /* ( */
```

is treated as two `(` and one `)`, so depth stays positive and the line is considered to have unbalanced parens. That drives multi-line accumulation and can join the next line incorrectly or cause incorrect expansion.

**When it shows up:** As soon as a line has both a block comment and parentheses (e.g. `MACRO( /* comment */ a, b )` or the above). Can cause wrong macro expansion or wrongly continued lines.

**Fix:** In the `while i < len` loop, add a branch for `b'/'` when `i+1 < len && bytes[i+1] == b'*'`: skip until `*/`, same as in `strip_block_comments`, so depth is only counted outside comments.

---

## 3. `#warning` does not expand macros (first use of `#warning` with a macro)

**Where:** `pipeline.rs` — `process_directive()` handling of `#warning`.

**What:** `#error` expands the rest of the line with `expand_line_reuse()` before pushing the diagnostic. `#warning` pushes the message using `rest` directly, so macros are not expanded.

**When it shows up:** As soon as you use something like `#warning FOO` with `FOO` defined (e.g. `#define FOO 1`). The message will show the token `FOO` instead of its expansion (e.g. `1`). GCC expands macros in `#warning`.

**Fix:** For `#warning`, do the same as for `#error`: expand `rest` with `expand_line_reuse(rest, &mut self.directive_expanding)` and use that string in the diagnostic message.

---

## 4. Octal constants in `#if` accept invalid digits 8 and 9 (first `#if` with 08/09)

**Where:** `conditionals.rs` — `tokenize_expr()`.

**What:** For octal numbers (after `0` and a digit), the loop uses `bytes[i].is_ascii_digit()`, which includes `8` and `9`. In C, octal literals may only use 0–7. So `#if 08` or `#if 09` is accepted and parsed as octal (e.g. 0 and 9, or wrong value) instead of being rejected or treated as decimal.

**When it shows up:** Any `#if` / `#elif` that uses `08` or `09` (e.g. `#if __GNUC__ < 08`). Can change condition outcome or hide typos.

**Fix:** In the octal branch, only advance while the byte is in `b'0'..=b'7'` (e.g. `bytes[i] >= b'0' && bytes[i] <= b'7'`), not `is_ascii_digit()`.

---

## 5. `#include_next` can return the same file (when same header appears in multiple paths)

**Where:** `includes.rs` — `resolve_include_next_path()`.

**What:** After finding the current file and setting `found_current = true`, the code returns the next `search_path` where `candidate.is_file()`, without checking that the resolved file is **different** from the current one. If the same header exists in two search paths (or via symlinks), `#include_next` can return the same file again instead of the "next" header.

**When it shows up:** When using `#include_next` and the header name resolves to the same path from a later search path (e.g. bundled vs system, or symlinks). Can cause infinite include loops or wrong header.

**Fix:** When `found_current` is true and a candidate file is found, resolve it (e.g. with `canonicalize` or the same resolution used for the current file) and only `return Some(...)` if it is different from the current file's resolved path.

---

## 6. Include-guard detection does not join continuation lines (guard split with `\`)

**Where:** `includes.rs` — `detect_include_guard()`.

**What:** Directive lines are processed with `trimmed.strip_prefix('#')` and optional trimming of a trailing `\`, but **continuation lines are not joined** before parsing. So a guard like:

```c
#ifndef FOO \
BAR
#define FOO BAR
#endif
```

is detected as guard macro `FOO` (from the first line only), not `FOOBAR`. Re-inclusion would then check `is_defined("FOO")` instead of `is_defined("FOOBAR")`, so the guard can be mis-detected and the file re-processed or skipped incorrectly.

**When it shows up:** Only when an include guard uses a backslash continuation in the `#ifndef` (or matching `#define`) line. Uncommon but valid.

**Fix:** Before scanning directives, run the same line-continuation joining as the rest of the preprocessor (e.g. reuse or mirror `join_continued_lines`), then run the guard scan on the joined lines (or a line-by-line view of the joined text).

---

## 7. Later / edge-case issues (brief)

- **Character literals in `#if`** (`conditionals.rs`): Multi-character literals like `'ab'` only use the first byte; C leaves this implementation-defined. Minor behavioral difference.
- **GNU linemarker flags** (`pipeline.rs`): For `# line num "file" flags`, the third token (e.g. `2` for "return from include") is not parsed; only line and filename are used. Minor.
- **`#pragma push_macro` / `pop_macro` for `__LINE__` / `__COUNTER__` / `__FILE__`**: These are not stored as normal entries in the macro table, so push saves `None` and pop does not truly restore/undefine them. Edge case when code pushes/pops these names.
- **`#line` with no number**: If the rest of the line (after expansion) is empty or does not start with a number, the directive is effectively ignored and `line_override` is unchanged. GCC may warn; currently silent.

---

## Summary order (when problem appears on real examples)

| Order | Issue | When it appears |
|-------|--------|------------------|
| 1 | `current_output_line_src` not updated after block comment | Any file with a multi-line `/* */` |
| 2 | `has_unbalanced_parens` ignores block comments | First line with `/*` and `(` on same line |
| 3 | `#warning` doesn't expand macros | First `#warning` with a macro name |
| 4 | Octal 08/09 accepted in `#if` | First `#if` using 08 or 09 |
| 5 | `#include_next` can return same file | `#include_next` with header in multiple paths |
| 6 | Include guard + continuation | Guard defined with `\` continuation |
| 7 | Various | Character literal in `#if`, linemarker flags, push/pop builtins, `#line` with no number |
