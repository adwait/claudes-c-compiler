//! C Preprocessor implementation.
//!
//! This module implements the ISO C11 preprocessor (translation phases 2-4):
//! - Line splicing (backslash-newline removal)
//! - Comment replacement (block and line comments)
//! - Directive processing and macro expansion
//!
//! # Example
//!
//! ```rust,ignore
//! use crate::frontend::preprocessor::Preprocessor;
//!
//! let mut pp = Preprocessor::new();
//! pp.set_filename("test.c");
//! pp.add_include_path("/usr/include");
//! pp.define_macro("DEBUG", "1");
//!
//! let source = r#"
//!     #ifdef DEBUG
//!     int debug = 1;
//!     #endif
//! "#;
//!
//! let expanded = pp.preprocess(source);
//! // expanded contains "int debug = 1;" with line markers
//! ```
//!
//! # Architecture
//!
//! The preprocessor is organized into several modules:
//!
//! - `pipeline`: Main `Preprocessor` struct and `preprocess()` entry point
//! - `macro_defs`: Macro definitions and expansion logic
//! - `conditionals`: Conditional compilation stack and expression evaluator
//! - `expr_eval`: Resolution of `defined()`, `__has_*` operators
//! - `includes`: Include file resolution with GCC-compatible search order
//! - `predefined_macros`: Standard and architecture-specific predefined macros
//! - `builtin_macros`: Fallback macros for standard headers
//! - `pragmas`: `#pragma` directive handlers
//! - `text_processing`: Line splicing and comment stripping
//! - `utils`: Character classification and string utilities

mod builtin_macros;
mod conditionals;
mod expr_eval;
mod includes;
mod macro_defs;
mod pipeline;
mod pragmas;
mod predefined_macros;
mod text_processing;
mod utils;

// Re-export the main public types
pub use pipeline::Preprocessor;

// Re-export bundled_include_dir for the driver's -print-file-name=include
pub use predefined_macros::bundled_include_dir;
