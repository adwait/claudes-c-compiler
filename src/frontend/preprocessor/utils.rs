//! Shared character/byte classification and utility functions for the preprocessor.
//!
//! All functions operate on bytes (`u8`) for performance, since C preprocessor
//! tokens are ASCII. UTF-8 multi-byte sequences in string literals are handled
//! by skipping/copying helpers that preserve them verbatim.

// Allow dead code for utility functions that are kept for API completeness
// and potential future use.
#![allow(dead_code)]

use std::borrow::Cow;

// pf:ensures:utils.is_ident_start.correct returns true for [a-zA-Z_]
/// Check if a byte can start a C identifier.
#[inline]
pub fn is_ident_start(b: u8) -> bool {
    b.is_ascii_alphabetic() || b == b'_'
}

// pf:ensures:utils.is_ident_cont.correct returns true for [a-zA-Z0-9_], $ when !asm_mode
/// Check if a byte can continue a C identifier.
///
/// When `asm_mode` is false, `$` is allowed (GCC extension for identifiers).
/// When `asm_mode` is true, `$` is not allowed so that AT&T assembly
/// immediates like `$MACRO_NAME` correctly trigger expansion of `MACRO_NAME`.
#[inline]
pub fn is_ident_cont(b: u8, asm_mode: bool) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || (!asm_mode && b == b'$')
}

// pf:requires:utils.bytes_to_str.ascii_only bytes must be valid ASCII
// pf:never:utils.bytes_to_str.never_on_non_ascii NEVER call on non-ASCII bytes
/// Convert a byte slice to a string reference.
///
/// # Safety
/// The caller must ensure the bytes are valid ASCII (0x00-0x7F).
/// This is an unchecked conversion for performance on hot paths.
#[inline]
pub fn bytes_to_str(bytes: &[u8]) -> &str {
    // SAFETY: Caller guarantees ASCII-only bytes, which are valid UTF-8
    unsafe { std::str::from_utf8_unchecked(bytes) }
}

/// Skip over a string literal starting at `pos` (which should point to the opening `"`).
/// Returns the position after the closing `"`, or `bytes.len()` if unterminated.
pub fn skip_string_literal(bytes: &[u8], mut pos: usize) -> usize {
    debug_assert!(pos < bytes.len() && bytes[pos] == b'"');
    pos += 1; // skip opening quote
    while pos < bytes.len() {
        match bytes[pos] {
            b'"' => return pos + 1,
            b'\\' if pos + 1 < bytes.len() => pos += 2, // skip escape sequence
            _ => pos += 1,
        }
    }
    pos
}

/// Skip over a character literal starting at `pos` (which should point to the opening `'`).
/// Returns the position after the closing `'`, or `bytes.len()` if unterminated.
pub fn skip_char_literal(bytes: &[u8], mut pos: usize) -> usize {
    debug_assert!(pos < bytes.len() && bytes[pos] == b'\'');
    pos += 1; // skip opening quote
    while pos < bytes.len() {
        match bytes[pos] {
            b'\'' => return pos + 1,
            b'\\' if pos + 1 < bytes.len() => pos += 2, // skip escape sequence
            _ => pos += 1,
        }
    }
    pos
}

/// Copy a string literal from `bytes` starting at `pos`, returning the literal
/// content (including quotes) and the position after the closing quote.
pub fn copy_string_literal(bytes: &[u8], pos: usize) -> (String, usize) {
    let start = pos;
    let end = skip_string_literal(bytes, pos);
    let content = bytes_to_str(&bytes[start..end]).to_string();
    (content, end)
}

/// Copy a character literal from `bytes` starting at `pos`, returning the literal
/// content (including quotes) and the position after the closing quote.
pub fn copy_char_literal(bytes: &[u8], pos: usize) -> (String, usize) {
    let start = pos;
    let end = skip_char_literal(bytes, pos);
    let content = bytes_to_str(&bytes[start..end]).to_string();
    (content, end)
}

/// Find the end of an identifier starting at `pos`.
/// Returns the position after the last identifier character.
pub fn skip_identifier(bytes: &[u8], mut pos: usize, asm_mode: bool) -> usize {
    while pos < bytes.len() && is_ident_cont(bytes[pos], asm_mode) {
        pos += 1;
    }
    pos
}

/// Extract an identifier from bytes starting at `start`.
/// Returns the identifier as a string slice.
pub fn extract_identifier<'a>(bytes: &'a [u8], start: usize, asm_mode: bool) -> &'a str {
    let end = skip_identifier(bytes, start, asm_mode);
    bytes_to_str(&bytes[start..end])
}

/// Skip whitespace (spaces and tabs only, not newlines).
#[inline]
pub fn skip_horizontal_whitespace(bytes: &[u8], mut pos: usize) -> usize {
    while pos < bytes.len() && (bytes[pos] == b' ' || bytes[pos] == b'\t') {
        pos += 1;
    }
    pos
}

/// Skip all whitespace including newlines.
#[inline]
pub fn skip_whitespace(bytes: &[u8], mut pos: usize) -> usize {
    while pos < bytes.len() && bytes[pos].is_ascii_whitespace() {
        pos += 1;
    }
    pos
}

/// Trim leading and trailing whitespace from a string.
#[inline]
pub fn trim(s: &str) -> &str {
    s.trim()
}

/// Trim leading whitespace from a string.
#[inline]
pub fn trim_start(s: &str) -> &str {
    s.trim_start()
}

/// Check if a string starts with a given prefix (case-sensitive).
#[inline]
pub fn starts_with(s: &str, prefix: &str) -> bool {
    s.starts_with(prefix)
}

/// Escape a string for use in a stringification result.
/// Escapes `"` and `\` characters per C11 6.10.3.2.
pub fn stringify_escape(s: &str) -> Cow<'_, str> {
    if s.contains('"') || s.contains('\\') {
        let mut result = String::with_capacity(s.len() + 8);
        for c in s.chars() {
            match c {
                '"' => result.push_str("\\\""),
                '\\' => result.push_str("\\\\"),
                _ => result.push(c),
            }
        }
        Cow::Owned(result)
    } else {
        Cow::Borrowed(s)
    }
}

/// Check if two adjacent characters would paste into an unintended token.
/// Used by the anti-paste guard to insert protective spaces.
#[inline]
pub fn would_paste_tokens(left: char, right: char) -> bool {
    // Check for operator pairs that could form multi-char operators
    let is_operator_pair = matches!(
        (left, right),
        ('+', '+') | ('+', '=') |
        ('-', '-') | ('-', '=') | ('-', '>') |
        ('*', '=') |
        ('/', '/') | ('/', '=') | ('/', '*') |
        ('%', '=') |
        ('&', '&') | ('&', '=') |
        ('|', '|') | ('|', '=') |
        ('^', '=') |
        ('!', '=') |
        ('=', '=') |
        ('<', '<') | ('<', '=') |
        ('>', '>') | ('>', '=') |
        ('.', '.') |  // could form .. or ...
        ('#', '#')
    );

    // Check for identifiers that could merge
    let is_ident_pair = (left.is_ascii_alphanumeric() || left == '_')
        && (right.is_ascii_alphanumeric() || right == '_');

    is_operator_pair || is_ident_pair
}

/// Sentinel bytes used for internal markers.
/// These cannot appear in valid C source text.
pub const BLUE_PAINT_MARKER: u8 = 0x01;
pub const PASTE_PROTECT_START: u8 = 0x02;
pub const PASTE_PROTECT_END: u8 = 0x03;

/// Strip all internal marker bytes from the output.
pub fn strip_markers(s: &str) -> String {
    if !s
        .as_bytes()
        .iter()
        .any(|&b| b == BLUE_PAINT_MARKER || b == PASTE_PROTECT_START || b == PASTE_PROTECT_END)
    {
        return s.to_string();
    }

    let mut result = String::with_capacity(s.len());
    for c in s.chars() {
        let b = c as u32;
        if b != BLUE_PAINT_MARKER as u32
            && b != PASTE_PROTECT_START as u32
            && b != PASTE_PROTECT_END as u32
        {
            result.push(c);
        }
    }
    result
}

/// Parse a hex digit to its numeric value.
#[inline]
pub fn hex_digit_value(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Parse an octal digit to its numeric value.
#[inline]
pub fn octal_digit_value(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'7' => Some(b - b'0'),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_ident_start() {
        assert!(is_ident_start(b'a'));
        assert!(is_ident_start(b'Z'));
        assert!(is_ident_start(b'_'));
        assert!(!is_ident_start(b'0'));
        assert!(!is_ident_start(b'$'));
        assert!(!is_ident_start(b' '));
    }

    #[test]
    fn test_is_ident_cont() {
        assert!(is_ident_cont(b'a', false));
        assert!(is_ident_cont(b'0', false));
        assert!(is_ident_cont(b'_', false));
        assert!(is_ident_cont(b'$', false)); // allowed when not asm_mode
        assert!(!is_ident_cont(b'$', true)); // disallowed in asm_mode
        assert!(!is_ident_cont(b' ', false));
    }

    #[test]
    fn test_skip_string_literal() {
        let bytes = b"\"hello\" world";
        assert_eq!(skip_string_literal(bytes, 0), 7);

        // b"\"hel\\\"lo\" world" = `"hel\"lo" world` (15 bytes)
        // 0:"  1:h  2:e  3:l  4:\  5:"  6:l  7:o  8:"  9: ...
        // After skip: position 9 (after closing quote at position 8)
        let bytes_with_escape = b"\"hel\\\"lo\" world";
        assert_eq!(skip_string_literal(bytes_with_escape, 0), 9);
    }

    #[test]
    fn test_skip_char_literal() {
        let bytes = b"'a' + 1";
        assert_eq!(skip_char_literal(bytes, 0), 3);

        let bytes_with_escape = b"'\\n' + 1";
        assert_eq!(skip_char_literal(bytes_with_escape, 0), 4);
    }

    #[test]
    fn test_stringify_escape() {
        assert_eq!(stringify_escape("hello"), Cow::Borrowed("hello"));
        assert_eq!(
            stringify_escape("he\"llo"),
            Cow::<str>::Owned("he\\\"llo".to_string())
        );
        assert_eq!(
            stringify_escape("he\\llo"),
            Cow::<str>::Owned("he\\\\llo".to_string())
        );
    }

    #[test]
    fn test_would_paste_tokens() {
        assert!(would_paste_tokens('+', '+'));
        assert!(would_paste_tokens('/', '/'));
        assert!(would_paste_tokens('a', 'b'));
        assert!(!would_paste_tokens('a', ' '));
        assert!(!would_paste_tokens(' ', 'b'));
    }

    #[test]
    fn test_strip_markers() {
        let s = "hello";
        assert_eq!(strip_markers(s), "hello");

        let with_marker = format!("he{}llo", BLUE_PAINT_MARKER as char);
        assert_eq!(strip_markers(&with_marker), "hello");
    }
}
