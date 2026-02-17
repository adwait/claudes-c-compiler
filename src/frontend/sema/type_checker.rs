//! Expression type inference for semantic analysis.
//!
//! ExprTypeChecker infers the CType of AST expressions using only sema-available
//! state (SymbolTable, TypeContext, FunctionInfo map). It does not depend on
//! IR-level state, making it suitable for use during semantic analysis.

use crate::common::fx_hash::FxHashMap;
use crate::common::symbol_table::SymbolTable;
use crate::common::types::CType;
use crate::frontend::parser::ast::{Expr, ExprId};
use crate::frontend::sema::{FunctionInfo, TypeContext};

/// Expression type checker for semantic analysis.
///
/// Operates on immutable references, does not modify state. Created fresh
/// for each expression type annotation with optional memoization cache.
pub struct ExprTypeChecker<'a> {
    pub symbols: &'a SymbolTable,
    pub types: &'a TypeContext,
    pub functions: &'a FxHashMap<String, FunctionInfo>,
    pub expr_types: Option<&'a FxHashMap<ExprId, CType>>,
}

impl<'a> ExprTypeChecker<'a> {
    pub fn new(
        symbols: &'a SymbolTable,
        types: &'a TypeContext,
        functions: &'a FxHashMap<String, FunctionInfo>,
    ) -> Self {
        Self {
            symbols,
            types,
            functions,
            expr_types: None,
        }
    }

    /// Set the memoization cache for expression types.
    pub fn with_cache(mut self, expr_types: &'a FxHashMap<ExprId, CType>) -> Self {
        self.expr_types = Some(expr_types);
        self
    }

    /// Infer the CType of an expression.
    ///
    /// Returns None if the type cannot be inferred with sema-available state.
    pub fn infer_expr_ctype(&self, expr: &Expr) -> Option<CType> {
        // Memoization: check cache first
        if let Some(cache) = self.expr_types {
            if let Some(ty) = cache.get(&expr.id()) {
                return Some(ty.clone());
            }
        }

        match expr {
            // Integer literals
            Expr::IntLiteral(_, _) => Some(CType::Int),
            Expr::UIntLiteral(_, _) => Some(CType::UInt),
            Expr::LongLiteral(_, _) => Some(CType::Long),
            Expr::ULongLiteral(_, _) => Some(CType::ULong),
            Expr::LongLongLiteral(_, _) => Some(CType::LongLong),
            Expr::ULongLongLiteral(_, _) => Some(CType::ULongLong),

            // Float literals
            Expr::FloatLiteral(_, _) => Some(CType::Double),
            Expr::FloatLiteralF32(_, _) => Some(CType::Float),
            Expr::FloatLiteralLongDouble(_, _, _) => Some(CType::LongDouble),

            // Imaginary literals
            Expr::ImaginaryLiteral(_, _) => Some(CType::ComplexDouble),
            Expr::ImaginaryLiteralF32(_, _) => Some(CType::ComplexFloat),
            Expr::ImaginaryLiteralLongDouble(_, _, _) => Some(CType::ComplexLongDouble),

            // Character and string literals
            Expr::CharLiteral(_, _) => Some(CType::Int),
            Expr::StringLiteral(_, _) => Some(CType::Pointer(Box::new(CType::Char), Default::default())),
            Expr::WideStringLiteral(_, _) => Some(CType::Pointer(Box::new(CType::Int), Default::default())),
            Expr::Char16StringLiteral(_, _) => Some(CType::Pointer(Box::new(CType::UShort), Default::default())),

            // Identifier resolution
            Expr::Identifier(name, _) => {
                // Check symbol table
                if let Some(sym) = self.symbols.lookup(name) {
                    return Some(sym.ty.clone());
                }
                // Check enum constants (GCC: enum constants are int)
                if self.types.enum_constants.contains_key(name) {
                    return Some(CType::Int);
                }
                // Check functions
                if let Some(func) = self.functions.get(name) {
                    // Function identifier has function type (decays to pointer in most contexts)
                    return Some(CType::Pointer(Box::new(CType::Int), Default::default())); // Simplified
                }
                None
            }

            // Sizeof and alignof always return size_t (represented as ULong)
            Expr::Sizeof(_, _) | Expr::Alignof(_, _) | Expr::AlignofExpr(_, _)
            | Expr::GnuAlignof(_, _) | Expr::GnuAlignofExpr(_, _) => Some(CType::ULong),

            // Casts resolve the target type
            Expr::Cast(ts, _, _) => {
                use crate::common::type_builder::TypeConvertContext;
                Some(self.types.resolve_type_spec_to_ctype(ts))
            }

            // Unary operators: most preserve operand type after promotion
            Expr::UnaryOp(_, inner, _) => self.infer_expr_ctype(inner),
            Expr::PostfixOp(_, inner, _) => self.infer_expr_ctype(inner),

            // Binary operators: return int for comparisons, otherwise apply usual arithmetic conversions
            Expr::BinaryOp(op, lhs, rhs, _) => {
                use crate::frontend::parser::ast::BinOp;
                if op.is_comparison() {
                    Some(CType::Int)
                } else {
                    // Simplified: return LHS type
                    self.infer_expr_ctype(lhs)
                }
            }

            // Assignments return the type of the LHS
            Expr::Assign(lhs, _, _) | Expr::CompoundAssign(_, lhs, _, _) => self.infer_expr_ctype(lhs),

            // Address-of wraps in pointer
            Expr::AddressOf(inner, _) => {
                let inner_ty = self.infer_expr_ctype(inner)?;
                Some(CType::Pointer(Box::new(inner_ty), Default::default()))
            }

            // Deref peels off pointer/array
            Expr::Deref(inner, _) => {
                let inner_ty = self.infer_expr_ctype(inner)?;
                match inner_ty {
                    CType::Pointer(elem, _) | CType::Array(elem, _) => Some(*elem),
                    _ => None,
                }
            }

            // Function calls return the function's return type
            Expr::FunctionCall(callee, _, _) => {
                if let Expr::Identifier(name, _) = callee.as_ref() {
                    if let Some(func) = self.functions.get(name) {
                        return Some(func.return_type.clone());
                    }
                }
                None
            }

            // Member access resolves through struct layouts
            Expr::MemberAccess(base, field, _) | Expr::PointerMemberAccess(base, field, _) => {
                let base_ty = self.infer_expr_ctype(base)?;
                // Simplified: would need to resolve struct layout here
                None
            }

            // Conditional returns the composite type of then/else branches
            Expr::Conditional(_, then_e, else_e, _) => {
                // Simplified: return then type
                self.infer_expr_ctype(then_e)
            }

            Expr::GnuConditional(cond, else_e, _) => {
                // Simplified: return cond type
                self.infer_expr_ctype(cond)
            }

            // Array subscript returns element type
            Expr::ArraySubscript(arr, _, _) => {
                let arr_ty = self.infer_expr_ctype(arr)?;
                match arr_ty {
                    CType::Array(elem, _) | CType::Pointer(elem, _) => Some(*elem),
                    _ => None,
                }
            }

            // Compound literal has the type from the type specifier
            Expr::CompoundLiteral(ts, _, _) => {
                use crate::common::type_builder::TypeConvertContext;
                Some(self.types.resolve_type_spec_to_ctype(ts))
            }

            // VaArg has the type from the type specifier
            Expr::VaArg(_, ts, _) => {
                use crate::common::type_builder::TypeConvertContext;
                Some(self.types.resolve_type_spec_to_ctype(ts))
            }

            // __builtin_types_compatible_p returns int
            Expr::BuiltinTypesCompatibleP(_, _, _) => Some(CType::Int),

            // LabelAddr returns void*
            Expr::LabelAddr(_, _) => Some(CType::Pointer(Box::new(CType::Void), Default::default())),

            // Comma operator returns type of RHS
            Expr::Comma(_, rhs, _) => self.infer_expr_ctype(rhs),

            // Generic selection and statement expressions: simplified to None for now
            _ => None,
        }
    }
}
