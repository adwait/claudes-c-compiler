//! Core preprocessor pipeline: Preprocessor struct, preprocess(), directive dispatch.

use std::path::PathBuf;

use crate::common::fx_hash::FxHashSet;
use crate::common::source::MacroExpansionInfo;
use crate::frontend::preprocessor::builtin_macros::define_all_builtin_macros;
use crate::frontend::preprocessor::conditionals::{ConditionalStack, eval_const_expr};
use crate::frontend::preprocessor::expr_eval::{resolve_defined_in_expr, replace_remaining_idents_with_zero};
use crate::frontend::preprocessor::includes::{
    resolve_include, detect_include_guard,
};
use crate::frontend::preprocessor::macro_defs::{
    strip_markers, expand_text, parse_macro_args, MacroDef, MacroTable,
};
use crate::frontend::preprocessor::predefined_macros::{
    define_predefined_macros, set_target_macros, set_pic, set_optimize, set_gnu89_inline,
    set_sse_macros, set_extended_simd_macros, set_strict_ansi, set_riscv_abi, set_riscv_march,
    bundled_include_dir as predefined_bundled_dir,
};
use crate::frontend::preprocessor::pragmas::{handle_pragma, PragmaState};
use crate::frontend::preprocessor::text_processing::{
    join_continued_lines, strip_block_comments, strip_line_comment, has_unbalanced_parens,
    split_first_word,
};
use crate::common::fx_hash::FxHashMap;

const MAX_PENDING_NEWLINES: usize = 100_000;

#[derive(Debug, Clone)]
pub struct PreprocessorDiagnostic {
    pub file: String,
    pub line: usize,
    pub col: usize,
    pub message: String,
}

pub struct Preprocessor {
    pub macro_table: MacroTable,
    pub filename: String,
    pub base_filename: String,
    pub line: usize,
    pub include_paths: Vec<String>,
    pub quote_include_paths: Vec<String>,
    pub system_include_paths: Vec<String>,
    pub after_include_paths: Vec<String>,
    pub include_resolve_cache: FxHashMap<(String, bool, String), Option<PathBuf>>,
    pub conditional_stack: ConditionalStack,
    pub errors: Vec<PreprocessorDiagnostic>,
    pub warnings: Vec<PreprocessorDiagnostic>,
    pub weak_pragmas: Vec<(String, Option<String>)>,
    pub redefine_extname_pragmas: Vec<(String, String)>,
    pub pragma_once_files: std::collections::HashSet<String>,
    pub asm_mode: bool,
    pub expanding: FxHashSet<String>,
    pub pending_line: String,
    pub pending_newlines: usize,
}

impl Preprocessor {
    pub fn new() -> Self {
        let mut macro_table = MacroTable::new(false);
        define_predefined_macros(&mut macro_table);
        define_all_builtin_macros(&mut macro_table);
        set_target_macros(&mut macro_table, "x86_64");
        Preprocessor {
            macro_table,
            filename: String::new(),
            base_filename: String::new(),
            line: 1,
            include_paths: Vec::new(),
            quote_include_paths: Vec::new(),
            system_include_paths: Vec::new(),
            after_include_paths: Vec::new(),
            include_resolve_cache: FxHashMap::default(),
            conditional_stack: ConditionalStack::new(),
            errors: Vec::new(),
            warnings: Vec::new(),
            weak_pragmas: Vec::new(),
            redefine_extname_pragmas: Vec::new(),
            pragma_once_files: std::collections::HashSet::new(),
            asm_mode: false,
            expanding: FxHashSet::default(),
            pending_line: String::new(),
            pending_newlines: 0,
        }
    }

    pub fn set_filename(&mut self, name: &str) {
        self.filename = name.to_string();
        if self.base_filename.is_empty() {
            self.base_filename = name.to_string();
        }
        self.macro_table.set_file(name);
        self.macro_table.set_base_file(&self.base_filename);
    }

    pub fn define_macro(&mut self, name: &str, value: &str) {
        self.macro_table.insert(
            name.to_string(),
            MacroDef {
                name: name.to_string(),
                is_function_like: false,
                params: vec![],
                is_variadic: false,
                has_named_variadic: false,
                body: value.to_string(),
            },
        );
    }

    pub fn undefine_macro(&mut self, name: &str) {
        self.macro_table.remove(name);
    }

    pub fn add_include_path(&mut self, path: &str) {
        self.include_paths.push(path.to_string());
    }

    pub fn add_quote_include_path(&mut self, path: &str) {
        self.quote_include_paths.push(path.to_string());
    }

    pub fn add_system_include_path(&mut self, path: &str) {
        self.system_include_paths.push(path.to_string());
    }

    pub fn add_after_include_path(&mut self, path: &str) {
        self.after_include_paths.push(path.to_string());
    }

    pub fn set_target(&mut self, target: &str) {
        set_target_macros(&mut self.macro_table, target);
    }

    pub fn set_pic(&mut self, enabled: bool) {
        set_pic(&mut self.macro_table, enabled);
    }

    pub fn set_optimize(&mut self, opt: bool, size: bool) {
        set_optimize(&mut self.macro_table, opt, size);
    }

    pub fn set_gnu89_inline(&mut self, gnu89: bool) {
        set_gnu89_inline(&mut self.macro_table, gnu89);
    }

    pub fn set_sse_macros(&mut self, no_sse: bool) {
        set_sse_macros(&mut self.macro_table, no_sse);
    }

    pub fn set_extended_simd_macros(
        &mut self,
        sse3: bool,
        ssse3: bool,
        sse4_1: bool,
        sse4_2: bool,
        avx: bool,
        avx2: bool,
    ) {
        set_extended_simd_macros(
            &mut self.macro_table,
            sse3, ssse3, sse4_1, sse4_2, avx, avx2,
        );
    }

    pub fn set_riscv_abi(&mut self, abi: &str) {
        set_riscv_abi(&mut self.macro_table, abi);
    }

    pub fn set_riscv_march(&mut self, march: &str) {
        set_riscv_march(&mut self.macro_table, march);
    }

    pub fn set_strict_ansi(&mut self, strict: bool) {
        set_strict_ansi(&mut self.macro_table, strict);
    }

    pub fn set_asm_mode(&mut self, asm: bool) {
        self.asm_mode = asm;
        self.macro_table.asm_mode = asm;
    }

    pub fn resolve_include_path(&mut self, path: &str, is_system: bool) -> Option<PathBuf> {
        resolve_include(
            path,
            is_system,
            &self.filename,
            &self.quote_include_paths,
            &self.include_paths,
            &self.system_include_paths,
            &self.after_include_paths,
            &mut self.include_resolve_cache,
        )
    }

    pub fn errors(&self) -> &[PreprocessorDiagnostic] {
        &self.errors[..]
    }

    pub fn warnings(&self) -> &[PreprocessorDiagnostic] {
        &self.warnings[..]
    }

    pub fn preprocess_force_include(&mut self, content: &str, path: &str) {
        let prev = self.filename.clone();
        self.set_filename(path);
        let _ = self.preprocess(content);
        self.filename = prev;
        self.macro_table.set_file(&self.filename);
    }

    pub fn preprocess(&mut self, source: &str) -> String {
        self.expanding.clear();
        self.pending_line.clear();
        self.pending_newlines = 0;

        let joined = join_continued_lines(source);
        let (stripped, _line_map) = strip_block_comments(joined.as_ref());

        let mut output = String::new();
        output.push_str(&format!("# 1 \"{}\"\n", self.filename.replace('\\', "\\\\").replace('"', "\\\"")));

        self.line = 1;
        self.macro_table.set_line(1);

        for line in stripped.lines() {
            let line_trimmed = line.trim_start();
            if line_trimmed.starts_with('#') {
                self.process_directive(line_trimmed);
                output.push('\n');
                self.line += 1;
                continue;
            }
            if !self.conditional_stack.is_active() {
                output.push('\n');
                self.line += 1;
                continue;
            }
            let line_no_comment = strip_line_comment(line);
            let line_str = line_no_comment.as_ref();
            if has_unbalanced_parens(line_str) {
                self.pending_line.push_str(line_str);
                self.pending_line.push('\n');
                self.pending_newlines += 1;
                if self.pending_newlines > MAX_PENDING_NEWLINES {
                    self.pending_line.clear();
                    self.pending_newlines = 0;
                }
                output.push('\n');
                self.line += 1;
                continue;
            }
            let to_expand = if self.pending_line.is_empty() {
                line_str.to_string()
            } else {
                let mut s = self.pending_line.clone();
                s.push_str(line_str);
                self.pending_line.clear();
                self.pending_newlines = 0;
                s
            };
            let expanded = expand_text(&to_expand, &self.macro_table, &mut self.expanding);
            output.push_str(&expanded);
            output.push('\n');
            self.line += 1;
        }

        self.macro_table.set_line(self.line);
        strip_markers(&output)
    }

    fn process_directive(&mut self, line: &str) {
        let (word, rest) = split_first_word(line);
        let word = match word {
            Some(w) => w,
            None => return,
        };
        let active = self.conditional_stack.is_active();
        match word {
            "define" => {
                if active {
                    self.process_define(rest);
                }
            }
            "undef" => {
                if active {
                    let name = rest.split_ascii_whitespace().next().unwrap_or("");
                    self.undefine_macro(name);
                }
            }
            "include" | "include_next" => {
                if active {
                    self.process_include(rest, word == "include_next");
                }
            }
            "if" => {
                let expr = rest;
                let resolved = resolve_defined_in_expr(expr, &self.macro_table);
                let expanded = expand_text(&resolved, &self.macro_table, &mut self.expanding);
                let zeroed = replace_remaining_idents_with_zero(&expanded);
                let val = eval_const_expr(&zeroed);
                self.conditional_stack.push(val != 0);
            }
            "ifdef" => {
                let name = rest.trim().split_ascii_whitespace().next().unwrap_or("");
                self.conditional_stack.push(self.macro_table.is_defined(name));
            }
            "ifndef" => {
                let name = rest.trim().split_ascii_whitespace().next().unwrap_or("");
                self.conditional_stack.push(!self.macro_table.is_defined(name));
            }
            "elif" => {
                let expr = rest;
                let resolved = resolve_defined_in_expr(expr, &self.macro_table);
                let expanded = expand_text(&resolved, &self.macro_table, &mut self.expanding);
                let zeroed = replace_remaining_idents_with_zero(&expanded);
                let val = eval_const_expr(&zeroed);
                self.conditional_stack.flip(val != 0);
            }
            "else" => {
                self.conditional_stack.flip(true);
            }
            "endif" => {
                self.conditional_stack.pop();
            }
            "error" => {
                if active {
                    let msg = rest.trim();
                    let msg = msg.trim_matches('"');
                    self.errors.push(PreprocessorDiagnostic {
                        file: self.filename.clone(),
                        line: self.line,
                        col: 1,
                        message: msg.to_string(),
                    });
                }
            }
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
            "pragma" => {
                if active {
                    let mut state = PragmaState {
                        weak_pragmas: &mut self.weak_pragmas,
                        redefine_extname_pragmas: &mut self.redefine_extname_pragmas,
                        pragma_once_files: &mut self.pragma_once_files,
                        asm_mode: self.asm_mode,
                        macro_table: &mut self.macro_table,
                        current_file: Some(self.filename.clone()),
                    };
                    if let Some(_tok) = handle_pragma(&mut state, rest) {
                        // Synthetic token would be emitted by caller when processing non-directive lines
                    }
                }
            }
            _ => {}
        }
    }

    fn process_define(&mut self, rest: &str) {
        let rest = rest.trim_start();
        let name_end = rest
            .bytes()
            .position(|b| !(b.is_ascii_alphanumeric() || b == b'_'))
            .unwrap_or(rest.len());
        let name = &rest[..name_end];
        if name.is_empty() {
            return;
        }
        let rest = rest[name_end..].trim_start();
        let (params, body) = if rest.starts_with('(') {
            let (args, end) = parse_macro_args(rest, 0);
            let body = rest[end..].trim_start().to_string();
            let params: Vec<String> = args.iter().map(|s| s.trim().to_string()).collect();
            (params, body)
        } else {
            (vec![], rest.to_string())
        };
        let is_function_like = !params.is_empty();
        let (is_variadic, has_named_variadic) = if params.last().map(|s| s.as_str()) == Some("...") {
            (true, false)
        } else if params.last().map(|s| s.ends_with("...")) == Some(true) {
            (true, true)
        } else {
            (false, false)
        };
        self.macro_table.insert(
            name.to_string(),
            MacroDef {
                name: name.to_string(),
                is_function_like,
                params,
                is_variadic,
                has_named_variadic,
                body,
            },
        );
    }

    fn process_include(&mut self, rest: &str, _include_next: bool) {
        let rest = rest.trim();
        let path = if rest.starts_with('"') {
            let end = rest[1..].find('"').unwrap_or(0);
            rest[1..1 + end].to_string()
        } else if rest.starts_with('<') {
            let end = rest[1..].find('>').unwrap_or(0);
            rest[1..1 + end].to_string()
        } else {
            let expanded = expand_text(rest, &self.macro_table, &mut self.expanding);
            expanded.replace(' ', "").replace('\t', "")
        };
        if path.is_empty() {
            self.errors.push(PreprocessorDiagnostic {
                file: self.filename.clone(),
                line: self.line,
                col: 1,
                message: "empty include path".to_string(),
            });
            return;
        }
        let is_system = rest.trim_start().starts_with('<');
        let resolved = resolve_include(
            &path,
            is_system,
            &self.filename,
            &self.quote_include_paths,
            &self.include_paths,
            &self.system_include_paths,
            &self.after_include_paths,
            &mut self.include_resolve_cache,
        );
        match resolved {
            Some(p) => {
                if let Ok(content) = std::fs::read_to_string(&p) {
                    let path_str = p.to_string_lossy().to_string();
                    if self.pragma_once_files.contains(&path_str) {
                        return;
                    }
                    if let Some(guard) = detect_include_guard(&content) {
                        if self.macro_table.is_defined(&guard) {
                            return;
                        }
                    }
                    let prev_file = self.filename.clone();
                    let prev_line = self.line;
                    self.set_filename(&path_str);
                    let _ = self.preprocess(&content);
                    self.filename = prev_file;
                    self.line = prev_line;
                    self.macro_table.set_file(&self.filename);
                } else {
                    self.errors.push(PreprocessorDiagnostic {
                        file: self.filename.clone(),
                        line: self.line,
                        col: 1,
                        message: format!("cannot read file: {}", p.display()),
                    });
                }
            }
            None => {
                self.errors.push(PreprocessorDiagnostic {
                    file: self.filename.clone(),
                    line: self.line,
                    col: 1,
                    message: format!("cannot find include file: {}", path),
                });
            }
        }
    }

    pub fn dump_defines(&self) -> String {
        let mut lines: Vec<String> = self
            .macro_table
            .macros
            .iter()
            .map(|(name, def)| {
                if def.is_function_like {
                    format!("#define {} ({}) {}", name, def.params.join(", "), def.body)
                } else {
                    format!("#define {} {}", name, def.body)
                }
            })
            .collect();
        lines.sort();
        lines.join("\n")
    }

    pub fn bundled_include_dir() -> Option<std::path::PathBuf> {
        predefined_bundled_dir()
    }

    /// Take collected macro expansion info for source manager (for "in expansion of macro" diagnostics).
    pub fn take_macro_expansion_info(&mut self) -> Vec<MacroExpansionInfo> {
        Vec::new()
    }
}
