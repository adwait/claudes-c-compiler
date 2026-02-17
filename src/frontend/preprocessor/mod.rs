//! C preprocessor: translation phases 2–4, directives, macro expansion, GCC-compatible output.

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

pub use macro_defs::{MacroDef, MacroTable};
pub use pipeline::{Preprocessor, PreprocessorDiagnostic};
