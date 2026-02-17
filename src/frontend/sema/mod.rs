//! Semantic analysis for the C compiler frontend.
//!
//! This module provides the SemanticAnalyzer which walks the parsed AST to:
//! - Build function signature database
//! - Populate TypeContext with struct layouts, typedefs, enum constants
//! - Annotate expressions with their inferred CTypes (expr_types map)
//! - Evaluate compile-time constants (const_values map)
//! - Emit diagnostics for detectable errors
//!
//! The output `SemaResult` is consumed by the IR lowerer.

pub mod type_context;
pub mod builtins;
pub mod const_eval;
pub mod type_checker;
pub mod analysis;

use crate::common::fx_hash::FxHashMap;
use crate::common::types::CType;
use crate::frontend::parser::ast::ExprId;
use crate::ir::reexports::IrConst;

pub use type_context::{TypeContext, FunctionTypedefInfo, TypeScopeFrame};
pub use builtins::{BuiltinInfo, BuiltinKind, BuiltinIntrinsic, is_builtin, get_builtin_info};
pub use const_eval::SemaConstEval;
pub use type_checker::ExprTypeChecker;
pub use analysis::SemanticAnalyzer;

/// Type alias for the expression type map.
pub type ExprTypeMap = FxHashMap<ExprId, CType>;

/// Type alias for the constant value map.
pub type ConstMap = FxHashMap<ExprId, IrConst>;

/// Function signature information collected during semantic analysis.
///
/// Stored for all functions: defined, declared as prototypes, and implicitly
/// declared from call sites (C89-style). The lowerer uses this as the
/// authoritative C-level function signature database.
#[derive(Debug, Clone)]
pub struct FunctionInfo {
    pub return_type: CType,
    pub params: Vec<(CType, Option<String>)>,
    pub variadic: bool,
    pub is_defined: bool,
    /// Sticky noreturn flag: persists across forward declarations and definitions.
    /// Set if any declaration/definition has `__attribute__((noreturn))` or `_Noreturn`.
    pub is_noreturn: bool,
}

/// Output of semantic analysis, consumed by the IR lowerer.
///
/// Contains all type metadata, expression annotations, and constant values
/// that the lowerer needs without re-deriving them from the AST.
#[derive(Debug)]
pub struct SemaResult {
    /// Function signatures for all functions (defined, declared, implicit).
    pub functions: FxHashMap<String, FunctionInfo>,
    
    /// Type system state: struct layouts, typedefs, enum constants.
    pub type_context: TypeContext,
    
    /// Per-expression type annotations (ExprId -> CType).
    /// Populated bottom-up during AST walk. The lowerer uses this as an
    /// O(1) fallback when its own IR-state-based inference cannot determine a type.
    pub expr_types: FxHashMap<ExprId, CType>,
    
    /// Pre-computed constant expression values (ExprId -> IrConst).
    /// The lowerer uses this as an O(1) fast path before falling back to
    /// its own eval_const_expr which handles IR-level cases.
    pub const_values: FxHashMap<ExprId, IrConst>,
}

impl SemaResult {
    pub fn new() -> Self {
        Self {
            functions: FxHashMap::default(),
            type_context: TypeContext::new(),
            expr_types: FxHashMap::default(),
            const_values: FxHashMap::default(),
        }
    }
}

impl Default for SemaResult {
    fn default() -> Self {
        Self::new()
    }
}
