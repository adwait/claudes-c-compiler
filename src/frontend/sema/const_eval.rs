//! Compile-time constant evaluation for semantic analysis.
//!
//! SemaConstEval evaluates constant expressions using only sema-available state
//! (TypeContext, SymbolTable, enum constants). It does not depend on IR-level
//! state like global addresses or alloca information.

use crate::common::const_eval::{eval_literal, eval_builtin_call, eval_binop_with_types, promote_sub_int};
use crate::common::const_arith::{negate_const, bitnot_const};
use crate::common::fx_hash::FxHashMap;
use crate::common::symbol_table::SymbolTable;
use crate::common::types::{CType, StructLayoutProvider};
use crate::frontend::parser::ast::{Expr, ExprId, SizeofArg, TypeSpecifier, BinOp, UnaryOp};
use crate::ir::reexports::IrConst;
use crate::frontend::sema::{FunctionInfo, TypeContext};

/// Compile-time constant evaluator for semantic analysis.
///
/// Evaluates expressions that can be determined at compile time without
/// IR-level state. Returns IrConst values matching the lowerer's result type.
pub struct SemaConstEval<'a> {
    pub types: &'a TypeContext,
    pub symbols: &'a SymbolTable,
    pub functions: &'a FxHashMap<String, FunctionInfo>,
    pub const_values: Option<&'a FxHashMap<ExprId, IrConst>>,
    pub expr_types: Option<&'a FxHashMap<ExprId, CType>>,
}

impl<'a> SemaConstEval<'a> {
    pub fn new(
        types: &'a TypeContext,
        symbols: &'a SymbolTable,
        functions: &'a FxHashMap<String, FunctionInfo>,
    ) -> Self {
        Self {
            types,
            symbols,
            functions,
            const_values: None,
            expr_types: None,
        }
    }

    /// Set the memoization caches for const values and expression types.
    pub fn with_caches(
        mut self,
        const_values: &'a FxHashMap<ExprId, IrConst>,
        expr_types: &'a FxHashMap<ExprId, CType>,
    ) -> Self {
        self.const_values = Some(const_values);
        self.expr_types = Some(expr_types);
        self
    }

    /// Evaluate a constant expression, returning an IrConst if computable.
    ///
    /// Returns None for:
    /// - Non-constant expressions (variable references, non-const function calls)
    /// - Expressions requiring IR-level state (global addresses, alloca)
    /// - Division by zero
    pub fn eval(&self, expr: &Expr) -> Option<IrConst> {
        // Memoization: check cache first
        if let Some(cache) = self.const_values {
            if let Some(val) = cache.get(&expr.id()) {
                return Some(*val);
            }
        }

        match expr {
            // Literals
            Expr::IntLiteral(..) | Expr::UIntLiteral(..) | Expr::LongLiteral(..)
            | Expr::ULongLiteral(..) | Expr::LongLongLiteral(..) | Expr::ULongLongLiteral(..)
            | Expr::CharLiteral(..) | Expr::FloatLiteral(..) | Expr::FloatLiteralF32(..)
            | Expr::FloatLiteralLongDouble(..) => eval_literal(expr),

            // Enum constants
            Expr::Identifier(name, _) => {
                self.types.enum_constants.get(name).map(|v| IrConst::I64(*v))
            }

            // Unary operators
            Expr::UnaryOp(op, inner, _) => self.eval_unary_op(*op, inner),

            // Binary operators
            Expr::BinaryOp(op, lhs, rhs, _) => self.eval_binop(*op, lhs, rhs),

            // Casts
            Expr::Cast(_, inner, _) => self.eval(inner), // Simplified: just evaluate inner

            // Sizeof
            Expr::Sizeof(arg, _) => self.eval_sizeof(arg),

            // Alignof variants
            Expr::Alignof(ts, _) => self.eval_alignof_type(ts, false),
            Expr::GnuAlignof(ts, _) => self.eval_alignof_type(ts, true),
            Expr::AlignofExpr(inner, _) => self.eval_alignof_expr(inner, false),
            Expr::GnuAlignofExpr(inner, _) => self.eval_alignof_expr(inner, true),

            // Ternary conditional
            Expr::Conditional(cond, then_e, else_e, _) => {
                let cond_val = self.eval(cond)?;
                if cond_val.is_nonzero() {
                    self.eval(then_e)
                } else {
                    self.eval(else_e)
                }
            }

            // GNU conditional (Elvis operator)
            Expr::GnuConditional(cond, else_e, _) => {
                let cond_val = self.eval(cond)?;
                if cond_val.is_nonzero() {
                    Some(cond_val)
                } else {
                    self.eval(else_e)
                }
            }

            // Builtin calls
            Expr::FunctionCall(callee, args, _) => {
                if let Expr::Identifier(name, _) = callee.as_ref() {
                    if name.starts_with("__builtin_") {
                        let eval_fn = |e: &Expr| self.eval(e);
                        return eval_builtin_call(name, args, &eval_fn);
                    }
                }
                None
            }

            // __builtin_types_compatible_p
            Expr::BuiltinTypesCompatibleP(_, _, _) => {
                // Simplified: always return 0 for now
                Some(IrConst::I32(0))
            }

            _ => None,
        }
    }

    fn eval_unary_op(&self, op: UnaryOp, inner: &Expr) -> Option<IrConst> {
        let val = self.eval(inner)?;
        
        // Get type for promotion
        let ty = self.expr_types.and_then(|map| map.get(&inner.id()));
        let is_unsigned = ty.map(|t| t.is_unsigned()).unwrap_or(false);

        match op {
            UnaryOp::Plus => Some(promote_sub_int(val, is_unsigned)),
            UnaryOp::Neg => negate_const(promote_sub_int(val, is_unsigned)),
            UnaryOp::BitNot => bitnot_const(promote_sub_int(val, is_unsigned)),
            UnaryOp::LogicalNot => Some(IrConst::I32(if val.is_nonzero() { 0 } else { 1 })),
            _ => None,
        }
    }

    fn eval_binop(&self, op: BinOp, lhs: &Expr, rhs: &Expr) -> Option<IrConst> {
        let lhs_val = self.eval(lhs)?;
        let rhs_val = self.eval(rhs)?;

        // Get types for signedness
        let lhs_ty = self.expr_types.and_then(|map| map.get(&lhs.id()));
        let rhs_ty = self.expr_types.and_then(|map| map.get(&rhs.id()));

        let lhs_size = lhs_ty.map(|t| t.size()).unwrap_or(4).max(4);
        let lhs_unsigned = lhs_ty.map(|t| t.is_unsigned()).unwrap_or(false);
        let rhs_size = rhs_ty.map(|t| t.size()).unwrap_or(4).max(4);
        let rhs_unsigned = rhs_ty.map(|t| t.is_unsigned()).unwrap_or(false);

        eval_binop_with_types(&op, &lhs_val, &rhs_val, lhs_size, lhs_unsigned, rhs_size, rhs_unsigned)
    }

    fn eval_sizeof(&self, arg: &SizeofArg) -> Option<IrConst> {
        let size = match arg {
            SizeofArg::Type(ts) => {
                let ctype = self.types.resolve_type_spec_to_ctype(ts);
                ctype.size_ctx(&*self.types.struct_layouts.borrow())
            }
            SizeofArg::Expr(e) => {
                let ty = self.expr_types.and_then(|map| map.get(&e.id()))?;
                ty.size_ctx(&*self.types.struct_layouts.borrow())
            }
        };
        Some(IrConst::I64(size as i64))
    }

    fn eval_alignof_type(&self, ts: &TypeSpecifier, is_gnu: bool) -> Option<IrConst> {
        let ctype = self.types.resolve_type_spec_to_ctype(ts);
        let align = if is_gnu {
            ctype.preferred_align_ctx(&*self.types.struct_layouts.borrow())
        } else {
            ctype.align_ctx(&*self.types.struct_layouts.borrow())
        };
        Some(IrConst::I64(align as i64))
    }

    fn eval_alignof_expr(&self, expr: &Expr, is_gnu: bool) -> Option<IrConst> {
        let ty = self.expr_types.and_then(|map| map.get(&expr.id()))?;
        let align = if is_gnu {
            ty.preferred_align_ctx(&*self.types.struct_layouts.borrow())
        } else {
            ty.align_ctx(&*self.types.struct_layouts.borrow())
        };
        Some(IrConst::I64(align as i64))
    }
}

impl TypeContext {
    /// Implement TypeConvertContext trait's resolve_type_spec_to_ctype method.
    ///
    /// For now, this is a simplified stub that delegates to type_builder.
    pub fn resolve_type_spec_to_ctype(&self, ts: &TypeSpecifier) -> CType {
        use crate::common::type_builder::TypeConvertContext;
        self.resolve_type_spec_to_ctype(ts)
    }
}
