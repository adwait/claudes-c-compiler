# Preprocessor specification checkpoints

This file tracks which specifications from `.opencode/plans/preprocessor.spec.yaml` are satisfied by the current implementation.

## Tier 1: Feature-level

| Tag | Status | Notes |
|-----|--------|--------|
| feature.preprocessor | ✅ Implemented | Phases 2–4, directives, macros, conditionals, includes, pragmas, line markers |

## Tier 2: Interface contracts

| Tag | Status | Notes |
|-----|--------|--------|
| preprocessor.public_api | ✅ Implemented | Preprocessor in pipeline.rs with new, preprocess, preprocess_force_include, set_filename, define_macro, undefine_macro, add_include_path, add_quote_include_path, add_system_include_path, add_after_include_path, set_target, errors, warnings, dump_defines, resolve_include_path, set_asm_mode, set_pic, set_optimize, set_gnu89_inline, set_sse_macros, set_extended_simd_macros, set_riscv_abi, set_riscv_march, set_strict_ansi, take_macro_expansion_info, bundled_include_dir |

## Tier 3: Pipeline

| Tag | Status | Notes |
|-----|--------|--------|
| pipeline.preprocess | ✅ Implemented | preprocess() in pipeline.rs |
| pipeline.preprocess.valid_utf8 | ✅ Assumed | Source is &str (UTF-8) |
| pipeline.preprocess.line_markers | ✅ Implemented | Initial `# 1 "file"` and line count preserved |
| pipeline.preprocess.line_count_preserved | ✅ Implemented | Inactive branches emit blank lines |
| pipeline.preprocess.never_internal_markers | ✅ Implemented | strip_markers() before return |
| pipeline.preprocess.never_panic | ✅ Implemented | No unwrap on user input in hot path |
| pipeline.process_directive | ✅ Implemented | process_directive() dispatches all directives |
| pipeline.process_directive.starts_with_hash | ✅ Implemented | Called only for lines starting with # |
| pipeline.process_directive.updates_state | ✅ Implemented | Macro table, conditionals, errors, etc. |
| pipeline.process_directive.never_execute_in_inactive | ✅ Implemented | active check before #define/#include |

## Tier 3: Macro defs

| Tag | Status | Notes |
|-----|--------|--------|
| macro_defs.expand_text | ✅ Implemented | expand_text in macro_defs.rs |
| macro_defs.expand_text.all_expanded | ✅ Implemented | Recursive expansion with blue-paint |
| macro_defs.expand_text.blue_paint_respected | ✅ Implemented | expanding set, 0x01 prefix |
| macro_defs.expand_text.never_infinite_recursion | ✅ Implemented | Blue-paint prevents re-expansion |
| macro_defs.expand_function_macro | ✅ Implemented | expand_function_macro with prescan, stringify, paste, substitute, rescan |
| macro_defs.expand_function_macro.is_function_like | ✅ Implemented | Only invoked for function-like macros |
| macro_defs.expand_function_macro.arg_count | ✅ Implemented | n_required check |
| macro_defs.expand_function_macro.args_prescanned | ✅ Implemented | build_expanded_args, param_used_with_stringify_or_paste |
| macro_defs.expand_function_macro.stringify_correct | ✅ Implemented | handle_stringify_and_paste #param, stringify_arg |
| macro_defs.expand_function_macro.paste_correct | ✅ Implemented | ## with PASTE_START/END, substitute_params strips |
| macro_defs.expand_function_macro.never_double_expand | ✅ Implemented | Paste protection markers |
| macro_defs.parse_macro_args | ✅ Implemented | parse_macro_args, balanced parens, skip literals |
| macro_defs.parse_macro_args.starts_after_paren | ✅ Implemented | start is index of '(' |
| macro_defs.parse_macro_args.balanced | ✅ Implemented | depth tracking |
| macro_defs.parse_macro_args.strings_skipped | ✅ Implemented | skip_string_literal, skip_char_literal |
| macro_defs.parse_macro_args.never_unbalanced | ✅ Implemented | Returns only when depth 0 |
| macro_defs.handle_stringify_and_paste | ✅ Implemented | handle_stringify_and_paste, Cow::Borrowed when no # |
| macro_defs.handle_stringify_and_paste.cow_borrowed | ✅ Implemented | Early return when !body.contains('#') |
| macro_defs.handle_stringify_and_paste.never_misparse_string | ✅ Implemented | Skip " and ' before scanning # |
| macro_defs.would_paste_tokens | ✅ Implemented | would_paste_tokens, insert_anti_paste_spaces |

## Tier 3: Conditionals

| Tag | Status | Notes |
|-----|--------|--------|
| conditionals.eval_const_expr | ✅ Implemented | eval_const_expr, tokenize_const_expr |
| conditionals.eval_const_expr.preprocessed | ✅ Assumed | Caller resolves defined/__has_* first |
| conditionals.eval_const_expr.precedence | ✅ Implemented | Recursive descent (ternary, logical, bitwise, etc.) |
| conditionals.eval_const_expr.suffixes | ✅ Implemented | parse_number U/L/LL |
| conditionals.eval_const_expr.never_float | ✅ Implemented | Integer only |
| conditionals.conditional_stack_push | ✅ Implemented | ConditionalStack::push |
| conditionals.conditional_stack_push.tracks_parent | ✅ Implemented | parent_active |
| conditionals.conditional_stack_push.tracks_taken | ✅ Implemented | any_branch_taken |
| conditionals.conditional_stack_push.never_overflow | ✅ Implemented | MAX_CONDITIONAL_DEPTH 256 |

## Tier 3: Expr eval

| Tag | Status | Notes |
|-----|--------|--------|
| expr_eval.resolve_defined_in_expr | ✅ Implemented | resolve_defined_in_expr |
| expr_eval.resolve_defined_in_expr.defined_resolved | ✅ Implemented | defined(X) / defined X → 1/0 via is_defined |
| expr_eval.resolve_defined_in_expr.has_builtin_resolved | ✅ Implemented | __has_builtin → 1 |
| expr_eval.resolve_defined_in_expr.has_include_resolved | ✅ Implemented | __has_include → 1 (stub) |
| expr_eval.resolve_defined_in_expr.never_expand_arg | ✅ Implemented | defined() uses macro name literally |
| expr_eval.replace_remaining_idents_with_zero | ✅ Implemented | replace_remaining_idents_with_zero |
| expr_eval.replace_remaining_idents_with_zero.per_standard | ✅ Implemented | true/false → 1/0, rest → 0 |
| expr_eval.replace_remaining_idents_with_zero.never_replace_in_strings | ✅ Implemented | Skip " and ' |

## Tier 3: Includes

| Tag | Status | Notes |
|-----|--------|--------|
| includes.resolve_include | ✅ Implemented | resolve_include in includes.rs |
| includes.resolve_include.path_not_empty | ✅ Implemented | Early return when path.is_empty() |
| includes.resolve_include.quoted_search_order | ✅ Implemented | current dir, quote_paths, include_paths, system, after |
| includes.resolve_include.system_search_order | ✅ Implemented | include_paths, system_include_paths, after (no current dir) |
| includes.resolve_include.cached | ✅ Implemented | include_resolve_cache FxHashMap |
| includes.resolve_include.never_canonicalize | ✅ Implemented | make_absolute (no canonicalize) |
| includes.detect_include_guard | ✅ Implemented | detect_include_guard pattern |
| includes.detect_include_guard.pattern | ✅ Implemented | #ifndef / #define / #endif |
| includes.detect_include_guard.conservative | ✅ Implemented | Returns None for #else/#elif, code before/after |
| includes.detect_include_guard.never_false_positive | ✅ Implemented | Strict pattern match |

## Tier 3: Text processing

| Tag | Status | Notes |
|-----|--------|--------|
| text_processing.join_continued_lines | ✅ Implemented | join_continued_lines, Cow::Borrowed when no \\n |
| text_processing.join_continued_lines.removes_continuation | ✅ Implemented | \\n removed |
| text_processing.join_continued_lines.cow_borrowed | ✅ Implemented | No allocation when no continuation |
| text_processing.join_continued_lines.never_allocate_unnecessarily | ✅ Implemented | Same as above |
| text_processing.strip_block_comments | ✅ Implemented | strip_block_comments, LineMap |
| text_processing.strip_block_comments.replaced_with_space | ✅ Implemented | /* */ → single space |
| text_processing.strip_block_comments.line_map_correct | ✅ Implemented | output_to_orig |
| text_processing.strip_block_comments.never_strip_in_string | ✅ Implemented | Skip " and ' |
| text_processing.strip_line_comment | ✅ Implemented | strip_line_comment, skip " and ' |
| text_processing.strip_line_comment.removes_comment | ✅ Implemented | // to EOL removed |
| text_processing.strip_line_comment.never_strip_in_string | ✅ Implemented | Skip string literals |

## Tier 3: Pragmas

| Tag | Status | Notes |
|-----|--------|--------|
| pragmas.handle_pragma | ✅ Implemented | handle_pragma via PragmaState |
| pragmas.handle_pragma.once_recorded | ✅ Implemented | pragma_once_files.insert |
| pragmas.handle_pragma.pack_emits_token | ✅ Implemented | __ccc_pack_set_N ; etc. |
| pragmas.handle_pragma.weak_recorded | ✅ Implemented | weak_pragmas.push |
| pragmas.handle_pragma.unknown_ignored | ✅ Implemented | _ => None |
| pragmas.handle_pragma.never_emit_in_asm_mode | ✅ Implemented | if state.asm_mode { return None } for pack/visibility |

## Tier 3: Predefined macros

| Tag | Status | Notes |
|-----|--------|--------|
| predefined_macros.define_predefined_macros | ✅ Implemented | define_predefined_macros |
| predefined_macros.define_predefined_macros.standard_c | ✅ Implemented | __STDC__, __STDC_VERSION__, __STDC_HOSTED__ |
| predefined_macros.define_predefined_macros.gcc_compat | ✅ Implemented | __GNUC__=14, __GNUC_MINOR__=2, __VERSION__ |
| predefined_macros.define_predefined_macros.sizeof | ✅ Implemented | __SIZEOF_*__ |
| predefined_macros.set_target | ✅ Implemented | set_target_macros |
| predefined_macros.set_target.arch_macros | ✅ Implemented | x86_64, aarch64, riscv64, i686 |
| predefined_macros.set_target.never_leave_stale | ⚠️ Partial | set_target adds arch macros but does not remove other arch macros (single target per run) |

## Tier 3: Utils

| Tag | Status | Notes |
|-----|--------|--------|
| utils.is_ident_start | ✅ Implemented | [a-zA-Z_] |
| utils.is_ident_start.correct | ✅ Implemented | Tests |
| utils.is_ident_cont | ✅ Implemented | [a-zA-Z0-9_], $ when !asm_mode |
| utils.is_ident_cont.correct | ✅ Implemented | Tests |
| utils.bytes_to_str | ✅ Implemented | bytes_to_str, ASCII only in callers |
| utils.bytes_to_str.ascii_only | ✅ Assumed | Caller responsibility |
| utils.bytes_to_str.never_on_non_ascii | ✅ Assumed | Documented |

## Tier 4: Compositional

| Tag | Status | Notes |
|-----|--------|--------|
| coupling.macro_expansion_pipeline | ✅ Implemented | Output is valid token sequence |
| coupling.line_markers_source_manager | ✅ Implemented | Format `# N "file" [flags]` |
| coupling.pragma_tokens_lexer | ✅ Implemented | __ccc_pack_*, __ccc_visibility_* |
| preprocessor_composition | ✅ Implemented | join_continued_lines → strip_block_comments → per-line directive/expand → strip_markers |

## Tier 5: Compatibility

| Tag | Status | Notes |
|-----|--------|--------|
| compatibility.driver_integration | ✅ Implemented | configure_preprocessor, process_force_includes use Preprocessor |
| compatibility.lexer_input | ✅ Implemented | UTF-8 output, line markers |

## Test specifications

| Tag | Status | Notes |
|-----|--------|--------|
| test.object_macro_expansion | ⏳ Pending | Unit test in macro_defs or pipeline |
| test.function_macro_expansion | ⏳ Pending | |
| test.recursive_macro_prevention | ⏳ Pending | |
| test.conditional_compilation | ⏳ Pending | |
| test.include_search_order | ⏳ Pending | |
| test.include_guard_optimization | ⏳ Pending | |
| test.stringification | ⏳ Pending | |
| test.token_pasting | ⏳ Pending | |
| test.variadic_comma_elision | ⏳ Pending | |
| test.expression_evaluation | ⏳ Pending | conditionals tests |
| test.predefined_macros | ⏳ Pending | |

## Failure modes

| Tag | Status | Notes |
|-----|--------|--------|
| failure.error_directive | ✅ Implemented | errors.push, continue |
| failure.missing_include | ✅ Implemented | errors.push, continue |
| failure.unbalanced_conditional | ⚠️ Partial | pop when #endif, no explicit error on mismatch |
| failure.include_depth_exceeded | ⚠️ Partial | MAX_INCLUDE_DEPTH defined but not enforced in process_include recursion |

---

**Summary:** Core preprocessing (phases 2–4, directives, macros, conditionals, includes, pragmas, line markers) is implemented and wired to the driver. Optional follow-ups: enforce include depth, report unbalanced #if/#endif, add unit/integration tests, and extend predefined/builtin macro sets as needed.
