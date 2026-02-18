//! Low-level text transformations for the preprocessor.
//!
//! Implements ISO C11 translation phases 2 and 3:
//! - Phase 2: Line splicing (backslash-newline removal)
//! - Phase 3: Comment replacement (block comments to single space)
//!
//! Also provides utilities for line comment stripping and parenthesis balancing.

// Allow dead code for utility functions kept for API completeness
#![allow(dead_code)]

use super::utils::{skip_char_literal, skip_string_literal};
use std::borrow::Cow;

/// Line map entry for tracking original line numbers after comment stripping.
/// When multi-line block comments are removed, this maps output line numbers
/// back to original source line numbers.
#[derive(Debug, Clone)]
pub struct LineMap {
    /// Maps output line index to original source line number (0-based).
    entries: Vec<usize>,
}

impl LineMap {
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }

    pub fn push(&mut self, original_line: usize) {
        self.entries.push(original_line);
    }

    /// Get the original line number for a given output line (0-based).
    pub fn get(&self, output_line: usize) -> Option<usize> {
        self.entries.get(output_line).copied()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

impl Default for LineMap {
    fn default() -> Self {
        Self::new()
    }
}

// pf:ensures:text_processing.join_continued_lines.removes_continuation
// pf:ensures:text_processing.join_continued_lines.cow_borrowed when no backslash-newline
// pf:never:text_processing.join_continued_lines.never_allocate_unnecessarily
/// Join continued lines by removing backslash-newline sequences.
///
/// This implements ISO C11 translation phase 2: each instance of a backslash
/// immediately followed by a newline is deleted, splicing physical source lines
/// into logical source lines.
///
/// Returns `Cow::Borrowed` if no continuations are found (common case), avoiding
/// allocation overhead.
pub fn join_continued_lines(source: &str) -> Cow<'_, str> {
    let bytes = source.as_bytes();

    // Fast path: scan for backslash-newline
    let mut has_continuation = false;
    let mut i = 0;
    while i + 1 < bytes.len() {
        if bytes[i] == b'\\' && bytes[i + 1] == b'\n' {
            has_continuation = true;
            break;
        }
        i += 1;
    }

    if !has_continuation {
        return Cow::Borrowed(source);
    }

    // Slow path: build result with continuations removed
    let mut result = String::with_capacity(source.len());
    let mut i = 0;
    while i < bytes.len() {
        if i + 1 < bytes.len() && bytes[i] == b'\\' && bytes[i + 1] == b'\n' {
            // Skip backslash-newline
            i += 2;
        } else {
            result.push(bytes[i] as char);
            i += 1;
        }
    }

    Cow::Owned(result)
}

// pf:ensures:text_processing.strip_block_comments.replaced_with_space per C11 5.1.1.2
// pf:ensures:text_processing.strip_block_comments.line_map_correct for multi-line comments
// pf:never:text_processing.strip_block_comments.never_strip_in_string
/// Strip block comments from source, replacing each with a single space.
///
/// This implements ISO C11 translation phase 3: each comment is replaced by a
/// single space character.
///
/// Returns `Cow::Borrowed` if no block comments are found (common case).
/// Also returns an optional `LineMap` for mapping output lines back to original
/// line numbers when multi-line comments are removed.
pub fn strip_block_comments(source: &str) -> (Cow<'_, str>, Option<LineMap>) {
    let bytes = source.as_bytes();

    // Fast path: check if there are any block comment starts
    if !bytes.windows(2).any(|w| w == b"/*") {
        return (Cow::Borrowed(source), None);
    }

    let mut result = String::with_capacity(source.len());
    let mut line_map = LineMap::new();
    let mut current_line = 0usize;
    let mut has_multiline_comment = false;
    let mut i = 0;

    while i < bytes.len() {
        // Track newlines for line mapping
        if bytes[i] == b'\n' {
            current_line += 1;
        }

        // Check for string literal - skip it entirely
        if bytes[i] == b'"' {
            let start = i;
            i = skip_string_literal(bytes, i);
            result.push_str(&source[start..i]);
            continue;
        }

        // Check for character literal - skip it entirely
        if bytes[i] == b'\'' {
            let start = i;
            i = skip_char_literal(bytes, i);
            result.push_str(&source[start..i]);
            continue;
        }

        // Check for block comment start
        if i + 1 < bytes.len() && bytes[i] == b'/' && bytes[i + 1] == b'*' {
            i += 2;
            let comment_start_line = current_line;

            // Find the end of the comment
            while i + 1 < bytes.len() {
                if bytes[i] == b'*' && bytes[i + 1] == b'/' {
                    i += 2;
                    break;
                }
                if bytes[i] == b'\n' {
                    current_line += 1;
                }
                i += 1;
            }

            // If comment crossed lines, record it
            if current_line > comment_start_line {
                has_multiline_comment = true;
            }

            // Replace comment with single space
            result.push(' ');
            continue;
        }

        // Check for line comment - we don't remove these here, that's per-line
        // during directive processing, but we need to not mistake // in strings

        // Regular character
        if bytes[i] == b'\n' {
            line_map.push(current_line);
        }
        result.push(bytes[i] as char);
        i += 1;
    }

    let line_map = if has_multiline_comment {
        Some(line_map)
    } else {
        None
    };

    (Cow::Owned(result), line_map)
}

// pf:ensures:text_processing.strip_line_comment.removes_comment
// pf:never:text_processing.strip_line_comment.never_strip_in_string
/// Strip a line comment (`// ...`) from a line.
///
/// Returns `Cow::Borrowed` if no line comment is found.
/// Correctly handles `//` inside string literals.
pub fn strip_line_comment(line: &str) -> Cow<'_, str> {
    let bytes = line.as_bytes();
    let mut i = 0;

    while i < bytes.len() {
        // Skip string literals
        if bytes[i] == b'"' {
            i = skip_string_literal(bytes, i);
            continue;
        }

        // Skip character literals
        if bytes[i] == b'\'' {
            i = skip_char_literal(bytes, i);
            continue;
        }

        // Check for line comment
        if i + 1 < bytes.len() && bytes[i] == b'/' && bytes[i + 1] == b'/' {
            // Found line comment - return everything before it
            return Cow::Owned(line[..i].to_string());
        }

        i += 1;
    }

    Cow::Borrowed(line)
}

/// Check if a line has unbalanced parentheses (more `(` than `)`).
/// Used for multi-line macro argument accumulation.
///
/// Correctly handles parentheses inside string and character literals.
pub fn has_unbalanced_parens(line: &str) -> bool {
    let bytes = line.as_bytes();
    let mut depth = 0i32;
    let mut i = 0;

    while i < bytes.len() {
        // Skip string literals
        if bytes[i] == b'"' {
            i = skip_string_literal(bytes, i);
            continue;
        }

        // Skip character literals
        if bytes[i] == b'\'' {
            i = skip_char_literal(bytes, i);
            continue;
        }

        match bytes[i] {
            b'(' => depth += 1,
            b')' => depth -= 1,
            _ => {}
        }

        i += 1;
    }

    depth > 0
}

/// Count the parenthesis balance in a line.
/// Returns positive if more `(` than `)`, negative if more `)` than `(`.
pub fn paren_balance(line: &str) -> i32 {
    let bytes = line.as_bytes();
    let mut depth = 0i32;
    let mut i = 0;

    while i < bytes.len() {
        // Skip string literals
        if bytes[i] == b'"' {
            i = skip_string_literal(bytes, i);
            continue;
        }

        // Skip character literals
        if bytes[i] == b'\'' {
            i = skip_char_literal(bytes, i);
            continue;
        }

        match bytes[i] {
            b'(' => depth += 1,
            b')' => depth -= 1,
            _ => {}
        }

        i += 1;
    }

    depth
}

/// Split a directive line into the directive keyword and its arguments.
/// Handles the case where the directive keyword might be immediately followed
/// by `(` (e.g., `#if(` which should split as `if` and `(`).
///
/// Returns `(keyword, rest)` where `rest` includes any whitespace and arguments.
pub fn split_first_word(line: &str) -> (&str, &str) {
    let trimmed = line.trim_start();
    let bytes = trimmed.as_bytes();

    // Find end of first word
    let mut end = 0;
    while end < bytes.len() {
        let b = bytes[end];
        if b.is_ascii_whitespace() || b == b'(' {
            break;
        }
        end += 1;
    }

    if end == 0 {
        return ("", trimmed);
    }

    let keyword = &trimmed[..end];
    let rest = &trimmed[end..];
    (keyword, rest)
}

/// Check if a line is a preprocessor directive (starts with `#`).
pub fn is_directive(line: &str) -> bool {
    line.trim_start().starts_with('#')
}

/// Extract the directive name from a directive line.
/// Returns `None` if the line is not a directive.
pub fn extract_directive_name(line: &str) -> Option<&str> {
    let trimmed = line.trim_start();
    if !trimmed.starts_with('#') {
        return None;
    }

    let after_hash = trimmed[1..].trim_start();
    let (name, _) = split_first_word(after_hash);
    if name.is_empty() {
        None
    } else {
        Some(name)
    }
}

/// Extract the arguments from a directive line (everything after the directive name).
pub fn extract_directive_args(line: &str) -> &str {
    let trimmed = line.trim_start();
    if !trimmed.starts_with('#') {
        return "";
    }

    let after_hash = trimmed[1..].trim_start();
    let (_, rest) = split_first_word(after_hash);
    rest.trim_start()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_join_continued_lines() {
        assert_eq!(join_continued_lines("hello"), Cow::Borrowed("hello"));
        assert_eq!(
            join_continued_lines("hel\\\nlo"),
            Cow::<str>::Owned("hello".to_string())
        );
        assert_eq!(
            join_continued_lines("a\\\nb\\\nc"),
            Cow::<str>::Owned("abc".to_string())
        );
    }

    #[test]
    fn test_strip_block_comments() {
        let (result, _) = strip_block_comments("hello");
        assert_eq!(result, "hello");

        let (result, _) = strip_block_comments("a /* comment */ b");
        assert_eq!(result, "a   b");

        // Don't strip inside strings
        let (result, _) = strip_block_comments("\"a /* not comment */ b\"");
        assert_eq!(result, "\"a /* not comment */ b\"");
    }

    #[test]
    fn test_strip_line_comment() {
        assert_eq!(strip_line_comment("hello"), Cow::Borrowed("hello"));
        assert_eq!(
            strip_line_comment("hello // world"),
            Cow::<str>::Owned("hello ".to_string())
        );

        // Don't strip inside strings
        assert_eq!(
            strip_line_comment("\"http://example.com\""),
            Cow::Borrowed("\"http://example.com\"")
        );
    }

    #[test]
    fn test_has_unbalanced_parens() {
        assert!(!has_unbalanced_parens("hello"));
        assert!(!has_unbalanced_parens("foo()"));
        assert!(!has_unbalanced_parens("foo(a, b)"));
        assert!(has_unbalanced_parens("foo("));
        assert!(has_unbalanced_parens("foo(a,"));
        assert!(!has_unbalanced_parens("foo(\")\")")); // ) inside string
    }

    #[test]
    fn test_split_first_word() {
        assert_eq!(split_first_word("define X 1"), ("define", " X 1"));
        assert_eq!(split_first_word("if(x)"), ("if", "(x)"));
        assert_eq!(split_first_word(""), ("", ""));
    }

    #[test]
    fn test_extract_directive_name() {
        assert_eq!(extract_directive_name("#define X 1"), Some("define"));
        assert_eq!(
            extract_directive_name("#  include <stdio.h>"),
            Some("include")
        );
        assert_eq!(extract_directive_name("not a directive"), None);
        assert_eq!(extract_directive_name("#"), None);
    }

    #[test]
    fn test_extract_directive_args() {
        assert_eq!(extract_directive_args("#define X 1"), "X 1");
        assert_eq!(extract_directive_args("#include <stdio.h>"), "<stdio.h>");
    }
}
