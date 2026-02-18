//! Main preprocessor pipeline.
//!
//! This module implements the `Preprocessor` struct and the main `preprocess()`
//! entry point, orchestrating all preprocessing phases: line splicing, comment
//! replacement, directive processing, and macro expansion.

use super::conditionals::{eval_const_expr, ConditionalStack};
use super::expr_eval::{replace_remaining_idents_with_zero, resolve_defined_in_expr};
use super::includes::{
    detect_include_guard, get_fallback_header, inject_header_builtins, normalize_include_path,
    IncludeResolver, MAX_INCLUDE_DEPTH,
};
use super::macro_defs::{expand_text, parse_define, MacroTable};
use super::pragmas::{handle_pragma, PragmaState};
use super::predefined_macros::{
    define_predefined_macros, set_extended_simd_macros, set_gnu89_inline, set_optimize, set_pic,
    set_riscv_abi, set_riscv_march, set_sse_macros, set_strict_ansi, set_target,
};
use super::text_processing::{
    has_unbalanced_parens, join_continued_lines, split_first_word, strip_block_comments,
    strip_line_comment,
};
use super::utils::strip_markers;
use crate::common::fx_hash::FxHashSet;
use crate::common::source::MacroExpansionInfo;
use std::fs;
use std::path::{Path, PathBuf};

/// Maximum number of pending newlines for multi-line macro arguments.
const MAX_PENDING_NEWLINES: usize = 100_000;

/// Diagnostic from preprocessor (errors and warnings).
#[derive(Debug, Clone)]
pub struct PreprocessorDiagnostic {
    pub file: String,
    pub line: usize,
    pub col: usize,
    pub message: String,
}

impl PreprocessorDiagnostic {
    pub fn new(file: &str, line: usize, col: usize, message: &str) -> Self {
        Self {
            file: file.to_string(),
            line,
            col,
            message: message.to_string(),
        }
    }
}

/// The main preprocessor.
pub struct Preprocessor {
    /// Macro table containing all defined macros.
    pub macros: MacroTable,
    /// Include file resolver with search paths.
    pub includes: IncludeResolver,
    /// Pragma handling state.
    pub pragma_state: PragmaState,
    /// Conditional compilation stack.
    conditional_stack: ConditionalStack,
    /// Current filename (for __FILE__ and error messages).
    current_file: String,
    /// Original source filename (for __BASE_FILE__).
    source_file: String,
    /// Include stack for tracking nested includes.
    include_stack: Vec<(String, usize)>,
    /// Collected errors (#error and include failures).
    errors: Vec<PreprocessorDiagnostic>,
    /// Collected warnings (#warning).
    warnings: Vec<PreprocessorDiagnostic>,
    /// Macro expansion tracking for diagnostics.
    macro_expansion_info: Vec<MacroExpansionInfo>,
    /// Reusable set for tracking expanding macros.
    expanding_set: FxHashSet<String>,
    /// Reusable set for directive-level expansion.
    directive_expanding: FxHashSet<String>,
    /// Pending multi-line accumulator.
    pending_line: String,
    /// Count of pending newlines.
    pending_newlines: usize,
}

impl Preprocessor {
    /// Create a new preprocessor with predefined macros loaded.
    pub fn new() -> Self {
        let mut macros = MacroTable::new();
        define_predefined_macros(&mut macros);

        Self {
            macros,
            includes: IncludeResolver::new(),
            pragma_state: PragmaState::new(),
            conditional_stack: ConditionalStack::new(),
            current_file: String::new(),
            source_file: String::new(),
            include_stack: Vec::new(),
            errors: Vec::new(),
            warnings: Vec::new(),
            macro_expansion_info: Vec::new(),
            expanding_set: FxHashSet::default(),
            directive_expanding: FxHashSet::default(),
            pending_line: String::new(),
            pending_newlines: 0,
        }
    }

    // ========================================================================
    // Configuration methods (called before preprocess)
    // ========================================================================

    /// Set the filename for __FILE__ and __BASE_FILE__.
    pub fn set_filename(&mut self, name: &str) {
        self.current_file = name.to_string();
        self.source_file = name.to_string();
        self.macros.set_file(name);

        // Set __BASE_FILE__ only once
        if !self.macros.is_defined("__BASE_FILE__") {
            self.macros
                .define("__BASE_FILE__", &format!("\"{}\"", name));
        }
    }

    /// Define an object-like macro (-D equivalent).
    pub fn define_macro(&mut self, name: &str, value: &str) {
        self.macros.define(name, value);
    }

    /// Remove a macro (-U equivalent).
    pub fn undefine_macro(&mut self, name: &str) {
        self.macros.undefine(name);
    }

    /// Add an -I include path.
    pub fn add_include_path(&mut self, path: &str) {
        self.includes.add_include_path(path);
    }

    /// Add an -iquote include path.
    pub fn add_quote_include_path(&mut self, path: &str) {
        self.includes.add_quote_include_path(path);
    }

    /// Add an -isystem include path.
    pub fn add_system_include_path(&mut self, path: &str) {
        self.includes.add_system_include_path(path);
    }

    /// Add an -idirafter include path.
    pub fn add_after_include_path(&mut self, path: &str) {
        self.includes.add_after_include_path(path);
    }

    /// Resolve an include path using the configured search paths.
    /// Used by the driver for -include option handling.
    pub fn resolve_include_path(&mut self, path: &str, is_system: bool) -> Option<PathBuf> {
        self.includes
            .resolve(path, is_system, &self.current_file, &self.source_file)
    }

    /// Switch target architecture.
    pub fn set_target(&mut self, target: &str) {
        set_target(&mut self.macros, target);
    }

    /// Set PIC/PIE mode.
    pub fn set_pic(&mut self, enabled: bool) {
        set_pic(&mut self.macros, enabled);
    }

    /// Set optimization macros.
    pub fn set_optimize(&mut self, opt: bool, size: bool) {
        set_optimize(&mut self.macros, opt, size);
    }

    /// Set GNU89 vs C99 inline semantics.
    pub fn set_gnu89_inline(&mut self, gnu89: bool) {
        set_gnu89_inline(&mut self.macros, gnu89);
    }

    /// Control SSE/SSE2/MMX macros.
    pub fn set_sse_macros(&mut self, no_sse: bool) {
        set_sse_macros(&mut self.macros, no_sse);
    }

    /// Control extended SIMD macros.
    pub fn set_extended_simd_macros(
        &mut self,
        sse3: bool,
        ssse3: bool,
        sse4_1: bool,
        sse4_2: bool,
        avx: bool,
        avx2: bool,
    ) {
        set_extended_simd_macros(&mut self.macros, sse3, ssse3, sse4_1, sse4_2, avx, avx2);
    }

    /// Set assembly preprocessing mode.
    pub fn set_asm_mode(&mut self, asm_mode: bool) {
        self.macros.asm_mode = asm_mode;
        self.pragma_state.asm_mode = asm_mode;
    }

    /// Set RISC-V float ABI.
    pub fn set_riscv_abi(&mut self, abi: &str) {
        set_riscv_abi(&mut self.macros, abi);
    }

    /// Set RISC-V march.
    pub fn set_riscv_march(&mut self, march: &str) {
        set_riscv_march(&mut self.macros, march);
    }

    /// Set strict ANSI mode.
    pub fn set_strict_ansi(&mut self, strict: bool) {
        set_strict_ansi(&mut self.macros, strict);
    }

    // ========================================================================
    // Output inspection methods
    // ========================================================================

    /// Get collected errors.
    pub fn errors(&self) -> &[PreprocessorDiagnostic] {
        &self.errors
    }

    /// Get collected warnings.
    pub fn warnings(&self) -> &[PreprocessorDiagnostic] {
        &self.warnings
    }

    /// Get weak pragma declarations.
    pub fn weak_pragmas(&self) -> &[(String, Option<String>)] {
        &self.pragma_state.weak_pragmas
    }

    /// Get redefine_extname pragma declarations.
    pub fn redefine_extname_pragmas(&self) -> &[(String, String)] {
        &self.pragma_state.redefine_extname_pragmas
    }

    /// Take macro expansion info for diagnostics.
    pub fn take_macro_expansion_info(&mut self) -> Vec<MacroExpansionInfo> {
        std::mem::take(&mut self.macro_expansion_info)
    }

    /// Dump all macros in GCC -dM format.
    pub fn dump_defines(&self) -> String {
        self.macros.dump_defines()
    }

    // ========================================================================
    // Main preprocessing entry point
    // ========================================================================

    // pf:requires:pipeline.preprocess.valid_utf8
    // pf:ensures:pipeline.preprocess.line_markers
    // pf:ensures:pipeline.preprocess.line_count_preserved
    // pf:never:pipeline.preprocess.never_internal_markers
    // pf:never:pipeline.preprocess.never_panic
    /// Main entry point. Preprocess source and return expanded text with line markers.
    pub fn preprocess(&mut self, source: &str) -> String {
        // Phase 2: Line splicing
        let joined = join_continued_lines(source);

        // Phase 3: Comment replacement
        let (stripped, line_map) = strip_block_comments(&joined);

        // Output buffer
        let mut output = String::with_capacity(source.len() * 2);

        // Initial line marker
        if !self.current_file.is_empty() {
            output.push_str(&format!("# 1 \"{}\"\n", self.current_file));
        }

        // Process line by line
        let mut line_num = 1;
        for line in stripped.lines() {
            // Update __LINE__ (may be remapped if we had multi-line block comments)
            let original_line = if let Some(ref map) = line_map {
                map.get(line_num).unwrap_or(line_num)
            } else {
                line_num
            };
            self.macros.set_line(original_line);

            // Strip line comments
            let line = strip_line_comment(line);

            // Handle pending multi-line accumulation
            if !self.pending_line.is_empty() {
                self.pending_line.push('\n');
                self.pending_line.push_str(&line);
                self.pending_newlines += 1;

                if self.pending_newlines > MAX_PENDING_NEWLINES {
                    // Safety limit reached - process what we have
                    let expanded = self.expand_line(&self.pending_line.clone());
                    output.push_str(&expanded);
                    for _ in 0..self.pending_newlines {
                        output.push('\n');
                    }
                    self.pending_line.clear();
                    self.pending_newlines = 0;
                } else if !has_unbalanced_parens(&self.pending_line) {
                    // Parens balanced - process accumulated line
                    let expanded = self.expand_line(&self.pending_line.clone());
                    output.push_str(&expanded);
                    for _ in 0..self.pending_newlines {
                        output.push('\n');
                    }
                    self.pending_line.clear();
                    self.pending_newlines = 0;
                }
                // Else continue accumulating
                line_num += 1;
                continue;
            }

            // Check if line is a directive
            let trimmed = line.trim();
            if trimmed.starts_with('#') {
                let directive_output = self.process_directive(trimmed, original_line);
                output.push_str(&directive_output);
                output.push('\n');
            } else if self.conditional_stack.is_active() {
                // Active context - expand macros
                if has_unbalanced_parens(&line) {
                    // Start multi-line accumulation
                    self.pending_line = line.to_string();
                    self.pending_newlines = 0;
                } else {
                    let expanded = self.expand_line(&line);
                    output.push_str(&expanded);
                    output.push('\n');
                }
            } else {
                // Inactive context - emit blank line to preserve line count
                output.push('\n');
            }

            line_num += 1;
        }

        // Handle any remaining pending content
        if !self.pending_line.is_empty() {
            let expanded = self.expand_line(&self.pending_line.clone());
            output.push_str(&expanded);
            for _ in 0..=self.pending_newlines {
                output.push('\n');
            }
            self.pending_line.clear();
        }

        // Strip internal markers from final output
        strip_markers(&output)
    }

    /// Process a -include file.
    pub fn preprocess_force_include(&mut self, content: &str, path: &str) {
        let saved_file = self.current_file.clone();
        self.current_file = path.to_string();

        // Process the content (macros persist)
        let _ = self.preprocess(content);

        self.current_file = saved_file;
    }

    // ========================================================================
    // Directive processing
    // ========================================================================

    // pf:requires:pipeline.process_directive.starts_with_hash
    // pf:ensures:pipeline.process_directive.updates_state
    // pf:never:pipeline.process_directive.never_execute_in_inactive
    /// Process a preprocessor directive.
    fn process_directive(&mut self, line: &str, line_num: usize) -> String {
        // Extract directive name and arguments
        let without_hash = line.trim_start_matches('#').trim_start();
        let (directive, args) = split_first_word(without_hash);

        // Some directives need to be processed even in inactive branches
        // to maintain proper conditional nesting
        match directive {
            "if" | "ifdef" | "ifndef" => {
                if self.conditional_stack.is_active() {
                    return self.handle_if_directive(directive, args, line_num);
                } else {
                    // In inactive branch - just track nesting
                    self.conditional_stack.push_inactive();
                    return String::new();
                }
            }
            "elif" | "elifdef" | "elifndef" => {
                return self.handle_elif_directive(directive, args, line_num);
            }
            "else" => {
                self.conditional_stack.flip_else();
                return String::new();
            }
            "endif" => {
                self.conditional_stack.pop();
                return String::new();
            }
            _ => {}
        }

        // All other directives only execute in active context
        if !self.conditional_stack.is_active() {
            return String::new();
        }

        match directive {
            "define" => {
                self.handle_define(args);
                String::new()
            }
            "undef" => {
                self.handle_undef(args);
                String::new()
            }
            "include" => self.handle_include(args, false, line_num),
            "include_next" => self.handle_include(args, true, line_num),
            "error" => {
                self.handle_error(args, line_num);
                String::new()
            }
            "warning" => {
                self.handle_warning(args, line_num);
                String::new()
            }
            "line" => {
                self.handle_line_directive(args);
                String::new()
            }
            "pragma" => self.handle_pragma_directive(args),
            "" => {
                // Null directive (just #)
                String::new()
            }
            _ => {
                // Unknown directive - silently ignore
                String::new()
            }
        }
    }

    /// Handle #if, #ifdef, #ifndef directives.
    fn handle_if_directive(&mut self, directive: &str, args: &str, _line_num: usize) -> String {
        let condition = match directive {
            "if" => self.evaluate_condition(args),
            "ifdef" => {
                let name = args.trim();
                self.macros.is_defined(name)
            }
            "ifndef" => {
                let name = args.trim();
                !self.macros.is_defined(name)
            }
            _ => false,
        };

        self.conditional_stack.push(condition);
        String::new()
    }

    /// Handle #elif, #elifdef, #elifndef directives.
    fn handle_elif_directive(&mut self, directive: &str, args: &str, _line_num: usize) -> String {
        let condition = match directive {
            "elif" => self.evaluate_condition(args),
            "elifdef" => {
                let name = args.trim();
                self.macros.is_defined(name)
            }
            "elifndef" => {
                let name = args.trim();
                !self.macros.is_defined(name)
            }
            _ => false,
        };

        self.conditional_stack.flip_elif(condition);
        String::new()
    }

    /// Evaluate a condition expression for #if/#elif.
    fn evaluate_condition(&mut self, expr: &str) -> bool {
        // Step 1: Resolve defined(), __has_builtin(), etc.
        // Note: __has_include is not currently supported in #if expressions
        // because the include resolver uses caching that requires mutation.
        // This means __has_include() will always return 0 in #if expressions.
        let resolved = resolve_defined_in_expr::<fn(&str, bool) -> bool>(expr, &self.macros, None);

        // Step 2: Macro expand
        self.directive_expanding.clear();
        let expanded = expand_text(&resolved, &self.macros, &mut self.directive_expanding);

        // Step 3: Resolve again (in case macros introduced new __has_*())
        let resolved2 =
            resolve_defined_in_expr::<fn(&str, bool) -> bool>(&expanded, &self.macros, None);

        // Step 4: Replace remaining identifiers with 0
        let final_expr = replace_remaining_idents_with_zero(&resolved2);

        // Step 5: Evaluate
        let result = eval_const_expr(&final_expr);
        result != 0
    }

    /// Handle #define directive.
    fn handle_define(&mut self, args: &str) {
        if let Some(def) = parse_define(args, self.macros.asm_mode) {
            self.macros.define_macro(def);
        }
    }

    /// Handle #undef directive.
    fn handle_undef(&mut self, args: &str) {
        let name = args.trim();
        self.macros.undefine(name);
    }

    /// Handle #include or #include_next directive.
    fn handle_include(&mut self, args: &str, is_next: bool, line_num: usize) -> String {
        let args = args.trim();

        // Parse include path
        let (path, is_system) = if args.starts_with('<') {
            // System include
            if let Some(end) = args.find('>') {
                (args[1..end].to_string(), true)
            } else {
                self.add_error(line_num, 1, "unterminated < in #include");
                return String::new();
            }
        } else if args.starts_with('"') {
            // Quoted include
            if args.len() > 1 {
                if let Some(end) = args[1..].find('"') {
                    (args[1..=end].to_string(), false)
                } else {
                    self.add_error(line_num, 1, "unterminated \" in #include");
                    return String::new();
                }
            } else {
                self.add_error(line_num, 1, "empty include path");
                return String::new();
            }
        } else {
            // Computed include - macro expand first
            self.directive_expanding.clear();
            let expanded = expand_text(args, &self.macros, &mut self.directive_expanding);
            let expanded = expanded.trim();
            let normalized = normalize_include_path(expanded);

            if normalized.starts_with('<') {
                if let Some(end) = normalized.find('>') {
                    (normalized[1..end].to_string(), true)
                } else {
                    self.add_error(line_num, 1, "invalid computed include path");
                    return String::new();
                }
            } else if normalized.starts_with('"') {
                if let Some(end) = normalized[1..].find('"') {
                    (normalized[1..=end].to_string(), false)
                } else {
                    self.add_error(line_num, 1, "invalid computed include path");
                    return String::new();
                }
            } else {
                self.add_error(line_num, 1, "invalid include path syntax");
                return String::new();
            }
        };

        // Check include depth
        if self.include_stack.len() >= MAX_INCLUDE_DEPTH {
            self.add_error(
                line_num,
                1,
                &format!("include depth exceeds {} levels", MAX_INCLUDE_DEPTH),
            );
            return String::new();
        }

        // Resolve include path
        let resolved = if is_next {
            self.includes
                .resolve_next(&path, &self.current_file, &self.source_file)
        } else {
            self.includes
                .resolve(&path, is_system, &self.current_file, &self.source_file)
        };

        let resolved_path = match resolved {
            Some(p) => p,
            None => {
                // Try fallback content for standard headers
                let header_name = Path::new(&path)
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or(&path);

                if let Some(fallback) = get_fallback_header(header_name) {
                    // Inject header builtins
                    inject_header_builtins(header_name, &mut self.macros);
                    return fallback.to_string();
                }

                // Also inject builtins even if no fallback content
                inject_header_builtins(header_name, &mut self.macros);

                self.add_error(line_num, 1, &format!("cannot find include file: {}", path));
                return String::new();
            }
        };

        // Check for #pragma once or include guard
        if self.includes.should_skip_file(&resolved_path, &self.macros) {
            return String::new();
        }

        // Read file content
        let content = match fs::read_to_string(&resolved_path) {
            Ok(c) => c,
            Err(e) => {
                self.add_error(
                    line_num,
                    1,
                    &format!("cannot read include file {}: {}", path, e),
                );
                return String::new();
            }
        };

        // Inject builtins for this header
        let header_name = resolved_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(&path);
        inject_header_builtins(header_name, &mut self.macros);

        // Save current state
        let saved_file = self.current_file.clone();
        let saved_line = self.macros.get_line();

        // Update current file
        self.current_file = resolved_path.to_string_lossy().to_string();
        self.include_stack.push((saved_file.clone(), saved_line));
        self.macros.set_file(&self.current_file);

        // Line marker for entering include
        let mut output = format!("# 1 \"{}\" 1\n", self.current_file);

        // Process included content
        output.push_str(&self.preprocess(&content));

        // Detect include guard after processing
        if let Some(guard) = detect_include_guard(&content) {
            self.includes.record_include_guard(&resolved_path, &guard);
        }

        // Restore state
        self.include_stack.pop();
        self.current_file = saved_file;
        self.macros.set_file(&self.current_file);
        self.macros.set_line(saved_line);

        // Line marker for returning from include
        output.push_str(&format!("# {} \"{}\" 2\n", saved_line, self.current_file));

        output
    }

    /// Handle #error directive.
    fn handle_error(&mut self, args: &str, line_num: usize) {
        let message = args.trim().trim_matches('"');
        self.add_error(line_num, 1, message);
    }

    /// Handle #warning directive.
    fn handle_warning(&mut self, args: &str, line_num: usize) {
        let message = args.trim().trim_matches('"');
        self.warnings.push(PreprocessorDiagnostic::new(
            &self.current_file,
            line_num,
            1,
            message,
        ));
    }

    /// Handle #line directive.
    fn handle_line_directive(&mut self, args: &str) {
        // Expand macros first
        self.directive_expanding.clear();
        let expanded = expand_text(args, &self.macros, &mut self.directive_expanding);
        let parts: Vec<&str> = expanded.split_whitespace().collect();

        if let Some(line_str) = parts.first() {
            if let Ok(line) = line_str.parse::<usize>() {
                self.macros.set_line(line);
            }
        }

        if let Some(file_str) = parts.get(1) {
            let file = file_str.trim_matches('"');
            self.current_file = file.to_string();
            self.macros.set_file(file);
        }
    }

    /// Handle #pragma directive.
    fn handle_pragma_directive(&mut self, args: &str) -> String {
        let result = handle_pragma(args, &mut self.macros, &mut self.pragma_state);

        if result.is_pragma_once {
            // Mark current file for #pragma once
            if !self.current_file.is_empty() {
                let path = PathBuf::from(&self.current_file);
                self.includes.mark_pragma_once(&path);
            }
        }

        result.synthetic_token.unwrap_or_default()
    }

    // ========================================================================
    // Line expansion
    // ========================================================================

    /// Expand macros in a line.
    fn expand_line(&mut self, line: &str) -> String {
        self.expanding_set.clear();
        expand_text(line, &self.macros, &mut self.expanding_set)
    }

    // ========================================================================
    // Error handling
    // ========================================================================

    fn add_error(&mut self, line: usize, col: usize, message: &str) {
        self.errors.push(PreprocessorDiagnostic::new(
            &self.current_file,
            line,
            col,
            message,
        ));
    }
}

impl Default for Preprocessor {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_basic_preprocessing() {
        let mut pp = Preprocessor::new();
        pp.set_filename("test.c");
        let result = pp.preprocess("int x = 42;");
        assert!(result.contains("int x = 42;"));
    }

    #[test]
    fn test_object_macro() {
        let mut pp = Preprocessor::new();
        pp.set_filename("test.c");
        let result = pp.preprocess("#define X 42\nint a = X;");
        assert!(result.contains("int a = 42;"));
    }

    #[test]
    fn test_function_macro() {
        let mut pp = Preprocessor::new();
        pp.set_filename("test.c");
        let result = pp.preprocess("#define F(a) ((a) + 1)\nint x = F(5);");
        assert!(result.contains("((5) + 1)"));
    }

    #[test]
    fn test_ifdef_defined() {
        let mut pp = Preprocessor::new();
        pp.set_filename("test.c");
        let result = pp.preprocess("#define FOO\n#ifdef FOO\nyes\n#endif");
        assert!(result.contains("yes"));
    }

    #[test]
    fn test_ifdef_undefined() {
        let mut pp = Preprocessor::new();
        pp.set_filename("test.c");
        let result = pp.preprocess("#ifdef UNDEFINED\nyes\n#else\nno\n#endif");
        assert!(result.contains("no"));
        assert!(!result.contains("yes"));
    }

    #[test]
    fn test_ifndef() {
        let mut pp = Preprocessor::new();
        pp.set_filename("test.c");
        let result = pp.preprocess("#ifndef UNDEFINED\nyes\n#endif");
        assert!(result.contains("yes"));
    }

    #[test]
    fn test_if_expression() {
        let mut pp = Preprocessor::new();
        pp.set_filename("test.c");
        let result = pp.preprocess("#if 1 + 1 == 2\nyes\n#endif");
        assert!(result.contains("yes"));

        let mut pp2 = Preprocessor::new();
        pp2.set_filename("test.c");
        let result2 = pp2.preprocess("#if 1 + 1 == 3\nyes\n#endif");
        assert!(!result2.contains("yes"));
    }

    #[test]
    fn test_elif() {
        let mut pp = Preprocessor::new();
        pp.set_filename("test.c");
        let result = pp.preprocess("#if 0\na\n#elif 1\nb\n#else\nc\n#endif");
        // Check for standalone b (as a line)
        assert!(
            result.contains("\nb\n") || result.ends_with("\nb"),
            "Expected 'b' line in result: {:?}",
            result
        );
        // Check that standalone a and c are not present
        assert!(
            !result.contains("\na\n") && !result.ends_with("\na"),
            "Did not expect 'a' line in result: {:?}",
            result
        );
        assert!(
            !result.contains("\nc\n") && !result.ends_with("\nc"),
            "Did not expect 'c' line in result: {:?}",
            result
        );
    }

    #[test]
    fn test_nested_conditionals() {
        let mut pp = Preprocessor::new();
        pp.set_filename("test.c");
        let result = pp.preprocess(
            "#if 1\n\
             outer\n\
             #if 0\n\
             inner_false\n\
             #else\n\
             inner_true\n\
             #endif\n\
             #endif",
        );
        assert!(result.contains("outer"));
        assert!(result.contains("inner_true"));
        assert!(!result.contains("inner_false"));
    }

    #[test]
    fn test_defined_operator() {
        let mut pp = Preprocessor::new();
        pp.set_filename("test.c");
        let result = pp.preprocess("#define FOO\n#if defined(FOO)\nyes\n#endif");
        assert!(result.contains("yes"));

        let mut pp2 = Preprocessor::new();
        pp2.set_filename("test.c");
        let result2 = pp2.preprocess("#if defined(UNDEFINED)\nyes\n#endif");
        assert!(!result2.contains("yes"));
    }

    #[test]
    fn test_undef() {
        let mut pp = Preprocessor::new();
        pp.set_filename("test.c");
        let result = pp.preprocess(
            "#define FOO 1\n\
             #undef FOO\n\
             #ifdef FOO\n\
             yes\n\
             #else\n\
             no\n\
             #endif",
        );
        assert!(result.contains("no"));
        assert!(!result.contains("yes"));
    }

    #[test]
    fn test_error_directive() {
        let mut pp = Preprocessor::new();
        pp.set_filename("test.c");
        let _ = pp.preprocess("#error \"test error message\"");
        assert!(!pp.errors().is_empty());
        assert!(pp.errors()[0].message.contains("test error message"));
    }

    #[test]
    fn test_warning_directive() {
        let mut pp = Preprocessor::new();
        pp.set_filename("test.c");
        let _ = pp.preprocess("#warning \"test warning\"");
        assert!(!pp.warnings().is_empty());
    }

    #[test]
    fn test_line_directive() {
        let mut pp = Preprocessor::new();
        pp.set_filename("test.c");
        let _ = pp.preprocess("#line 100 \"other.c\"");
        // After #line, __LINE__ should be updated
    }

    #[test]
    fn test_predefined_macros() {
        let mut pp = Preprocessor::new();
        pp.set_filename("test.c");

        // __STDC__ should be defined
        let result = pp.preprocess("#ifdef __STDC__\nyes\n#endif");
        assert!(result.contains("yes"));

        // __GNUC__ should be defined
        let mut pp2 = Preprocessor::new();
        pp2.set_filename("test.c");
        let result2 = pp2.preprocess("#ifdef __GNUC__\nyes\n#endif");
        assert!(result2.contains("yes"));
    }

    #[test]
    fn test_stringify() {
        let mut pp = Preprocessor::new();
        pp.set_filename("test.c");
        let result = pp.preprocess("#define STR(x) #x\nSTR(hello)");
        assert!(result.contains("\"hello\""));
    }

    #[test]
    fn test_token_paste() {
        let mut pp = Preprocessor::new();
        pp.set_filename("test.c");
        let result = pp.preprocess("#define PASTE(a, b) a ## b\nPASTE(foo, bar)");
        assert!(
            result.contains("foobar"),
            "Expected 'foobar' in result: {:?}",
            result
        );
    }

    #[test]
    fn test_variadic_macro() {
        let mut pp = Preprocessor::new();
        pp.set_filename("test.c");
        let result = pp.preprocess("#define VA(...) __VA_ARGS__\nVA(a, b, c)");
        assert!(result.contains("a, b, c"));
    }

    #[test]
    fn test_define_macro_api() {
        let mut pp = Preprocessor::new();
        pp.set_filename("test.c");
        pp.define_macro("MY_MACRO", "123");
        let result = pp.preprocess("int x = MY_MACRO;");
        assert!(result.contains("int x = 123;"));
    }

    #[test]
    fn test_undefine_macro_api() {
        let mut pp = Preprocessor::new();
        pp.set_filename("test.c");
        pp.define_macro("MY_MACRO", "123");
        pp.undefine_macro("MY_MACRO");
        let result = pp.preprocess("#ifdef MY_MACRO\nyes\n#else\nno\n#endif");
        assert!(result.contains("no"));
    }
}
