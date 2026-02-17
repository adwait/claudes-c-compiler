//! TypeContext: Module-level type state with undo-log scope management.
//!
//! This module provides the central repository for struct layouts, typedefs,
//! enum constants, and function typedef information during semantic analysis.
//! The TypeContext uses an undo-log pattern for O(changes) scope push/pop
//! operations instead of O(total-map-size) cloning.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use crate::common::fx_hash::{FxHashMap, FxHashSet};
use crate::common::types::{CType, RcLayout, RcStr, StructLayout, target_is_32bit};
use crate::frontend::parser::ast::{ParamDecl, TypeSpecifier};

/// Function typedef information (AST-level, not resolved CType).
///
/// Stores the original AST syntax so the lowerer can perform its own
/// resolution with full lowering context. Used for both bare function
/// typedefs (`typedef int func_t(int)`) and function pointer typedefs
/// (`typedef int (*fptr_t)(int)`).
#[derive(Debug, Clone)]
pub struct FunctionTypedefInfo {
    pub return_type: TypeSpecifier,
    pub params: Vec<ParamDecl>,
    pub variadic: bool,
}

/// Undo-log frame for reverting TypeContext modifications when a scope exits.
///
/// Tracks added and shadowed entries across five maps: enum_constants,
/// struct_layouts, ctype_cache, typedefs, and typedef_alignments. On pop,
/// added entries are removed and shadowed entries are restored.
#[derive(Debug, Default)]
pub struct TypeScopeFrame {
    pub enums_added: Vec<String>,
    pub struct_layouts_added: Vec<String>,
    pub struct_layouts_shadowed: Vec<(String, RcLayout)>,
    pub ctype_cache_added: Vec<String>,
    pub ctype_cache_shadowed: Vec<(String, CType)>,
    pub typedefs_added: Vec<String>,
    pub typedefs_shadowed: Vec<(String, CType)>,
    pub typedef_alignments_added: Vec<String>,
    pub typedef_alignments_shadowed: Vec<(String, usize)>,
}

/// Central type-system repository for semantic analysis and lowering.
///
/// Contains struct layouts, typedefs, enum constants, and function typedef
/// info. Supports scoped insertion via undo-log frames for O(changes)
/// scope management cost.
#[derive(Debug)]
pub struct TypeContext {
    /// Struct/union field layouts indexed by key (e.g., "struct.Foo").
    /// Uses Rc<StructLayout> for cheap cloning (reference count bump).
    pub struct_layouts: RefCell<FxHashMap<String, RcLayout>>,
    
    /// Enum constant name-to-value mapping.
    pub enum_constants: FxHashMap<String, i64>,
    
    /// Typedef name-to-resolved-CType mapping.
    pub typedefs: FxHashMap<String, CType>,
    
    /// Per-typedef alignment overrides from __attribute__((aligned(N))).
    pub typedef_alignments: FxHashMap<String, usize>,
    
    /// Bare function typedefs (e.g., `typedef int func_t(int)`).
    pub function_typedefs: FxHashMap<String, FunctionTypedefInfo>,
    
    /// Set of typedef names that are function pointer types.
    pub func_ptr_typedefs: FxHashSet<String>,
    
    /// Function pointer typedef metadata.
    pub func_ptr_typedef_info: FxHashMap<String, FunctionTypedefInfo>,
    
    /// Typedef names that alias enum types (for unsigned bitfield treatment).
    pub enum_typedefs: FxHashSet<String>,
    
    /// Packed enum definitions for forward-reference size lookups.
    /// Maps enum tag name to its EnumType for size computation.
    pub packed_enum_types: FxHashMap<String, crate::common::types::EnumType>,
    
    /// Cached return types for known functions.
    pub func_return_ctypes: FxHashMap<String, CType>,
    
    /// Cache for named struct/union CType resolution.
    /// Uses RefCell for interior mutability in type_spec_to_ctype (&self methods).
    pub ctype_cache: RefCell<FxHashMap<String, CType>>,
    
    /// Undo-log frames for scope management.
    pub scope_stack: RefCell<Vec<TypeScopeFrame>>,
    
    /// Counter for generating unique anonymous struct/union keys.
    /// Uses Cell for interior mutability since type_spec_to_ctype takes &self.
    pub anon_ctype_counter: Cell<u32>,
}

impl TypeContext {
    /// Create a new TypeContext with platform-specific builtin typedefs.
    pub fn new() -> Self {
        let mut ctx = Self {
            struct_layouts: RefCell::new(FxHashMap::default()),
            enum_constants: FxHashMap::default(),
            typedefs: FxHashMap::default(),
            typedef_alignments: FxHashMap::default(),
            function_typedefs: FxHashMap::default(),
            func_ptr_typedefs: FxHashSet::default(),
            func_ptr_typedef_info: FxHashMap::default(),
            enum_typedefs: FxHashSet::default(),
            packed_enum_types: FxHashMap::default(),
            func_return_ctypes: FxHashMap::default(),
            ctype_cache: RefCell::new(FxHashMap::default()),
            scope_stack: RefCell::new(Vec::new()),
            anon_ctype_counter: Cell::new(0),
        };
        ctx.seed_builtin_typedefs();
        ctx
    }

    /// Seed builtin typedefs for standard C types, target-aware.
    ///
    /// On ILP32 (i686): size_t -> UInt, int64_t -> LongLong
    /// On LP64 (x86-64, arm64, riscv64): size_t -> ULong, int64_t -> Long
    fn seed_builtin_typedefs(&mut self) {
        let is_32bit = target_is_32bit();
        
        // Exact-width integer types
        self.typedefs.insert("int8_t".to_string(), CType::Char);
        self.typedefs.insert("uint8_t".to_string(), CType::UChar);
        self.typedefs.insert("int16_t".to_string(), CType::Short);
        self.typedefs.insert("uint16_t".to_string(), CType::UShort);
        self.typedefs.insert("int32_t".to_string(), CType::Int);
        self.typedefs.insert("uint32_t".to_string(), CType::UInt);
        
        if is_32bit {
            // ILP32: long is 32-bit, long long is 64-bit
            self.typedefs.insert("int64_t".to_string(), CType::LongLong);
            self.typedefs.insert("uint64_t".to_string(), CType::ULongLong);
        } else {
            // LP64: long is 64-bit
            self.typedefs.insert("int64_t".to_string(), CType::Long);
            self.typedefs.insert("uint64_t".to_string(), CType::ULong);
        }
        
        // size_t and related types
        if is_32bit {
            self.typedefs.insert("size_t".to_string(), CType::UInt);
            self.typedefs.insert("ssize_t".to_string(), CType::Int);
            self.typedefs.insert("ptrdiff_t".to_string(), CType::Int);
            self.typedefs.insert("intptr_t".to_string(), CType::Int);
            self.typedefs.insert("uintptr_t".to_string(), CType::UInt);
        } else {
            self.typedefs.insert("size_t".to_string(), CType::ULong);
            self.typedefs.insert("ssize_t".to_string(), CType::Long);
            self.typedefs.insert("ptrdiff_t".to_string(), CType::Long);
            self.typedefs.insert("intptr_t".to_string(), CType::Long);
            self.typedefs.insert("uintptr_t".to_string(), CType::ULong);
        }
        
        // POSIX and system types
        if is_32bit {
            self.typedefs.insert("pid_t".to_string(), CType::Int);
            self.typedefs.insert("off_t".to_string(), CType::Int);
            self.typedefs.insert("time_t".to_string(), CType::Int);
        } else {
            self.typedefs.insert("pid_t".to_string(), CType::Int);
            self.typedefs.insert("off_t".to_string(), CType::Long);
            self.typedefs.insert("time_t".to_string(), CType::Long);
        }
        
        // va_list (GCC builtin)
        self.typedefs.insert("__builtin_va_list".to_string(), CType::Pointer(Box::new(CType::Void), Default::default()));
        self.typedefs.insert("va_list".to_string(), CType::Pointer(Box::new(CType::Void), Default::default()));
        
        // FILE and other opaque types (represented as void* for simplicity)
        self.typedefs.insert("FILE".to_string(), CType::Pointer(Box::new(CType::Void), Default::default()));
        
        // pthread types (opaque, represented as unsigned long)
        self.typedefs.insert("pthread_t".to_string(), CType::ULong);
        self.typedefs.insert("pthread_mutex_t".to_string(), CType::ULong);
    }

    /// Push a new scope frame onto the undo-log stack.
    pub fn push_scope(&self) {
        self.scope_stack.borrow_mut().push(TypeScopeFrame::default());
    }

    /// Pop the current scope frame and revert all modifications.
    ///
    /// Removes added entries and restores shadowed entries. Special handling
    /// for struct layouts: does not overwrite a full definition with an empty
    /// forward-declaration when restoring.
    pub fn pop_scope(&mut self) {
        let frame = self.scope_stack.borrow_mut().pop()
            .expect("pop_scope called without matching push_scope");

        // Remove added entries
        for key in frame.enums_added {
            self.enum_constants.remove(&key);
        }
        for key in frame.struct_layouts_added {
            self.struct_layouts.borrow_mut().remove(&key);
        }
        for key in frame.typedefs_added {
            self.typedefs.remove(&key);
        }
        for key in frame.ctype_cache_added {
            self.ctype_cache.borrow_mut().remove(&key);
        }
        for key in frame.typedef_alignments_added {
            self.typedef_alignments.remove(&key);
        }

        // Restore shadowed entries
        for (key, old_layout) in frame.struct_layouts_shadowed {
            // CRITICAL: Don't restore forward-decl over full definition.
            // A struct defined inside a function body but forward-declared
            // in an outer scope should retain its complete layout after
            // the inner scope exits.
            if old_layout.fields.is_empty() {
                if let Some(current) = self.struct_layouts.borrow().get(&key) {
                    if !current.fields.is_empty() {
                        continue; // Keep the full definition
                    }
                }
            }
            self.struct_layouts.borrow_mut().insert(key, old_layout);
        }

        for (key, old_ty) in frame.typedefs_shadowed {
            self.typedefs.insert(key, old_ty);
        }
        for (key, old_ct) in frame.ctype_cache_shadowed {
            self.ctype_cache.borrow_mut().insert(key, old_ct);
        }
        for (key, old_align) in frame.typedef_alignments_shadowed {
            self.typedef_alignments.insert(key, old_align);
        }
    }

    /// Insert a typedef with scope tracking.
    ///
    /// If a scope frame is active, records the insertion for undo on pop.
    /// If the typedef already exists, saves the old value as a shadowed entry.
    pub fn insert_typedef_scoped(&mut self, name: String, ctype: CType) {
        let mut scope_stack = self.scope_stack.borrow_mut();
        if let Some(frame) = scope_stack.last_mut() {
            if let Some(old_ty) = self.typedefs.get(&name) {
                frame.typedefs_shadowed.push((name.clone(), old_ty.clone()));
            } else {
                frame.typedefs_added.push(name.clone());
            }
        }
        self.typedefs.insert(name, ctype);
    }

    /// Insert a struct layout with scope tracking.
    ///
    /// If a scope frame is active, records the insertion for undo on pop.
    /// If the layout already exists, saves the old value as a shadowed entry.
    pub fn insert_struct_layout_scoped(&mut self, key: String, layout: StructLayout) {
        self.insert_struct_layout_scoped_rc(key, std::rc::Rc::new(layout));
    }
    
    /// Insert a struct layout (Rc-wrapped) with scope tracking.
    fn insert_struct_layout_scoped_rc(&mut self, key: String, layout: RcLayout) {
        let mut scope_stack = self.scope_stack.borrow_mut();
        if let Some(frame) = scope_stack.last_mut() {
            let mut layouts = self.struct_layouts.borrow_mut();
            if let Some(old_layout) = layouts.get(&key) {
                frame.struct_layouts_shadowed.push((key.clone(), old_layout.clone()));
            } else {
                frame.struct_layouts_added.push(key.clone());
            }
            layouts.insert(key, layout);
        } else {
            self.struct_layouts.borrow_mut().insert(key, layout);
        }
    }

    /// Insert a struct layout with scope tracking (for &self methods).
    ///
    /// Borrows both the struct_layouts map and the scope_stack to record
    /// the insertion. Used by type_spec_to_ctype which takes &self.
    pub fn insert_struct_layout_scoped_from_ref(&self, key: &str, layout: RcLayout) {
        let key = key.to_string();
        let mut scope_stack = self.scope_stack.borrow_mut();
        if let Some(frame) = scope_stack.last_mut() {
            let mut layouts = self.struct_layouts.borrow_mut();
            if let Some(old_layout) = layouts.get(&key) {
                frame.struct_layouts_shadowed.push((key.clone(), old_layout.clone()));
            } else {
                frame.struct_layouts_added.push(key.clone());
            }
            layouts.insert(key, layout);
        } else {
            self.struct_layouts.borrow_mut().insert(key, layout);
        }
    }

    /// Insert an enum constant with scope tracking.
    pub fn insert_enum_constant_scoped(&mut self, name: String, value: i64) {
        let mut scope_stack = self.scope_stack.borrow_mut();
        if let Some(frame) = scope_stack.last_mut() {
            if !self.enum_constants.contains_key(&name) {
                frame.enums_added.push(name.clone());
            }
            // Note: we don't track shadowing for enum constants since C doesn't
            // allow shadowing enum constants in the same scope
        }
        self.enum_constants.insert(name, value);
    }
    
    /// Insert an enum constant with scope tracking (alias for compatibility).
    pub fn insert_enum_scoped(&mut self, name: String, value: i64) {
        self.insert_enum_constant_scoped(name, value);
    }

    /// Invalidate ctype_cache entry with scope tracking.
    ///
    /// Used when a struct tag gets redefined/completed. Records the cache
    /// entry removal for undo on scope pop.
    pub fn invalidate_ctype_cache_scoped(&mut self, key: &str) {
        let mut scope_stack = self.scope_stack.borrow_mut();
        if let Some(frame) = scope_stack.last_mut() {
            if let Some(old_ct) = self.ctype_cache.borrow_mut().remove(key) {
                frame.ctype_cache_shadowed.push((key.to_string(), old_ct));
            }
        } else {
            self.ctype_cache.borrow_mut().remove(key);
        }
    }

    /// Invalidate ctype_cache entry with scope tracking (for &self methods).
    pub fn invalidate_ctype_cache_scoped_from_ref(&self, key: &str) {
        let mut scope_stack = self.scope_stack.borrow_mut();
        if let Some(frame) = scope_stack.last_mut() {
            if let Some(old_ct) = self.ctype_cache.borrow_mut().remove(key) {
                frame.ctype_cache_shadowed.push((key.to_string(), old_ct));
            }
        } else {
            self.ctype_cache.borrow_mut().remove(key);
        }
    }

    /// Generate a unique anonymous struct/union key.
    ///
    /// Returns a key like "__anon_struct_0", "__anon_struct_1", etc.
    /// The counter is monotonically increasing across the entire analysis.
    pub fn next_anon_struct_id(&self) -> u32 {
        let id = self.anon_ctype_counter.get();
        self.anon_ctype_counter.set(id + 1);
        id
    }

    /// Get a struct layout by key.
    pub fn get_struct_layout(&self, key: &str) -> Option<RcLayout> {
        self.struct_layouts.borrow().get(key).cloned()
    }

    /// Borrow the struct_layouts map (used by lowerer for ABI classification).
    pub fn borrow_struct_layouts(&self) -> std::cell::Ref<FxHashMap<String, RcLayout>> {
        self.struct_layouts.borrow()
    }
    
    /// Borrow the struct_layouts map mutably.
    pub fn borrow_struct_layouts_mut(&self) -> std::cell::RefMut<FxHashMap<String, RcLayout>> {
        self.struct_layouts.borrow_mut()
    }

    /// Insert an enum constant (non-scoped version for top-level).
    pub fn insert_enum(&mut self, name: String, value: i64) {
        self.enum_constants.insert(name, value);
    }
    
    /// Insert a typedef alignment with scope tracking.
    pub fn insert_typedef_alignment_scoped(&mut self, name: String, alignment: usize) {
        let mut scope_stack = self.scope_stack.borrow_mut();
        if let Some(frame) = scope_stack.last_mut() {
            if let Some(old_align) = self.typedef_alignments.get(&name) {
                frame.typedef_alignments_shadowed.push((name.clone(), *old_align));
            } else {
                frame.typedef_alignments_added.push(name.clone());
            }
        }
        self.typedef_alignments.insert(name, alignment);
    }
    
    /// Insert a struct layout from a &self context (used by type resolution).
    pub fn insert_struct_layout_from_ref(&self, key: &str, layout: RcLayout) {
        self.insert_struct_layout_scoped_from_ref(key, layout);
    }

    /// Convert a struct/union tag name to its layout key.
    ///
    /// Format: "struct.TagName" or "union.TagName"
    pub fn struct_key(tag: &str, is_union: bool) -> String {
        if is_union {
            format!("union.{}", tag)
        } else {
            format!("struct.{}", tag)
        }
    }

    /// Convert an anonymous struct ID to its layout key.
    pub fn anon_struct_key(id: u32) -> String {
        format!("__anon_struct_{}", id)
    }
}

/// Extract function pointer typedef information from a ParamDecl.
///
/// Used by lowerer's stmt.rs for type resolution.
pub fn extract_fptr_typedef_info(
    _type_spec: &crate::frontend::parser::ast::TypeSpecifier,
    _derived: &[crate::frontend::parser::ast::DerivedDeclarator],
) -> Option<FunctionTypedefInfo> {
    // Stub: would extract function pointer typedef info from param decl
    None
}

impl Default for TypeContext {
    fn default() -> Self {
        Self::new()
    }
}
