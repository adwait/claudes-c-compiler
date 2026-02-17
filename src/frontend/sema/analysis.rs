//! Main semantic analysis pass: AST walker and TypeConvertContext implementation.

use std::cell::RefCell;

use crate::common::error::DiagnosticEngine;
use crate::common::fx_hash::FxHashSet;
use crate::common::symbol_table::SymbolTable;
use crate::common::type_builder::TypeConvertContext;
use crate::common::types::{CType, EnumType, RcLayout, StructLayout};
use crate::frontend::parser::ast::{
    Declaration, EnumVariant, Expr, ExternalDecl, FunctionDef, ParamDecl,
    StructFieldDecl, TranslationUnit, TypeSpecifier,
};
use crate::frontend::sema::{SemaResult, FunctionInfo, TypeContext, ExprTypeChecker, SemaConstEval};

/// The main semantic analyzer that walks the AST to collect type information.
pub struct SemanticAnalyzer {
    pub symbol_table: SymbolTable,
    pub result: SemaResult,
    pub enum_counter: i64,
    pub diagnostics: RefCell<Option<DiagnosticEngine>>,
    pub defined_structs: RefCell<FxHashSet<String>>,
}

impl SemanticAnalyzer {
    /// Create a new semantic analyzer with fresh state.
    pub fn new() -> Self {
        Self {
            symbol_table: SymbolTable::new(),
            result: SemaResult::new(),
            enum_counter: 0,
            diagnostics: RefCell::new(None),
            defined_structs: RefCell::new(FxHashSet::default()),
        }
    }

    /// Attach a diagnostic engine for error reporting.
    pub fn set_diagnostics(&mut self, engine: DiagnosticEngine) {
        *self.diagnostics.borrow_mut() = Some(engine);
    }

    /// Reclaim the diagnostic engine after analysis.
    pub fn take_diagnostics(&mut self) -> DiagnosticEngine {
        self.diagnostics.borrow_mut().take()
            .expect("take_diagnostics called without set_diagnostics")
    }

    /// Analyze the translation unit.
    ///
    /// Returns Ok(()) if no errors occurred, or Err(error_count) otherwise.
    pub fn analyze(&mut self, tu: &TranslationUnit) -> Result<(), usize> {
        for decl in &tu.decls {
            match decl {
                ExternalDecl::FunctionDef(fd) => self.analyze_function_def(fd),
                ExternalDecl::Declaration(d) => self.analyze_declaration(d),
                ExternalDecl::TopLevelAsm(_) => (), // No semantic content
            }
        }

        // Check for errors
        if let Some(ref diag) = *self.diagnostics.borrow() {
            if diag.has_errors() {
                return Err(diag.error_count());
            }
        }
        Ok(())
    }

    /// Consume the analyzer and return the collected results.
    pub fn into_result(self) -> SemaResult {
        self.result
    }

    fn analyze_function_def(&mut self, _fd: &FunctionDef) {
        // Stub: would push scope, analyze parameters, analyze body, check -Wreturn-type, pop scope
    }

    fn analyze_declaration(&mut self, _decl: &Declaration) {
        // Stub: would collect enum constants, resolve types, register symbols
    }

    fn analyze_expr(&mut self, _expr: &Expr) {
        // Stub: would recurse into subexpressions, annotate types and constants
    }
}

impl Default for SemanticAnalyzer {
    fn default() -> Self {
        Self::new()
    }
}

// TypeConvertContext trait implementation for SemanticAnalyzer
impl TypeConvertContext for SemanticAnalyzer {
    fn resolve_typedef(&self, name: &str) -> CType {
        self.result.type_context.typedefs.get(name).cloned().unwrap_or(CType::Int)
    }

    fn resolve_struct_or_union(
        &self,
        name: &Option<String>,
        _fields: &Option<Vec<StructFieldDecl>>,
        is_union: bool,
        _is_packed: bool,
        _pragma_pack: Option<usize>,
        _struct_aligned: Option<usize>,
    ) -> CType {
        // Stub: would compute layout and insert into TypeContext
        if let Some(tag) = name {
            let key = TypeContext::struct_key(tag, is_union);
            if is_union {
                CType::Union(key.into())
            } else {
                CType::Struct(key.into())
            }
        } else {
            let id = self.result.type_context.next_anon_struct_id();
            let key = TypeContext::anon_struct_key(id);
            if is_union {
                CType::Union(key.into())
            } else {
                CType::Struct(key.into())
            }
        }
    }

    fn resolve_enum(&self, name: &Option<String>, _variants: &Option<Vec<EnumVariant>>, is_packed: bool) -> CType {
        CType::Enum(EnumType {
            name: name.clone(),
            variants: vec![], // Stub
            is_packed,
        })
    }

    fn resolve_typeof_expr(&self, _expr: &Expr) -> CType {
        // Stub: would use ExprTypeChecker
        CType::Int
    }

    fn eval_const_expr_as_usize(&self, _expr: &Expr) -> Option<usize> {
        // Stub: would use SemaConstEval
        None
    }
}

// Also implement for &SemanticAnalyzer (required by some callers)
impl TypeConvertContext for &SemanticAnalyzer {
    fn resolve_typedef(&self, name: &str) -> CType {
        (*self).resolve_typedef(name)
    }

    fn resolve_struct_or_union(
        &self,
        name: &Option<String>,
        fields: &Option<Vec<StructFieldDecl>>,
        is_union: bool,
        is_packed: bool,
        pragma_pack: Option<usize>,
        struct_aligned: Option<usize>,
    ) -> CType {
        (*self).resolve_struct_or_union(name, fields, is_union, is_packed, pragma_pack, struct_aligned)
    }

    fn resolve_enum(&self, name: &Option<String>, variants: &Option<Vec<EnumVariant>>, is_packed: bool) -> CType {
        (*self).resolve_enum(name, variants, is_packed)
    }

    fn resolve_typeof_expr(&self, expr: &Expr) -> CType {
        (*self).resolve_typeof_expr(expr)
    }

    fn eval_const_expr_as_usize(&self, expr: &Expr) -> Option<usize> {
        (*self).eval_const_expr_as_usize(expr)
    }
}

// Implement TypeConvertContext for TypeContext as well (used by const_eval)
impl TypeConvertContext for TypeContext {
    fn resolve_typedef(&self, name: &str) -> CType {
        self.typedefs.get(name).cloned().unwrap_or(CType::Int)
    }

    fn resolve_struct_or_union(
        &self,
        name: &Option<String>,
        _fields: &Option<Vec<StructFieldDecl>>,
        is_union: bool,
        _is_packed: bool,
        _pragma_pack: Option<usize>,
        _struct_aligned: Option<usize>,
    ) -> CType {
        // Stub: simplified lookup
        if let Some(tag) = name {
            let key = TypeContext::struct_key(tag, is_union);
            if is_union {
                CType::Union(key.into())
            } else {
                CType::Struct(key.into())
            }
        } else {
            CType::Int // Fallback
        }
    }

    fn resolve_enum(&self, name: &Option<String>, _variants: &Option<Vec<EnumVariant>>, is_packed: bool) -> CType {
        CType::Enum(EnumType {
            name: name.clone(),
            variants: vec![],
            is_packed,
        })
    }

    fn resolve_typeof_expr(&self, _expr: &Expr) -> CType {
        CType::Int // Fallback
    }

    fn eval_const_expr_as_usize(&self, _expr: &Expr) -> Option<usize> {
        None
    }
}
