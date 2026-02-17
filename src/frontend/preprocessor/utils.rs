//! Shared character/byte classification and string helpers for the preprocessor.
//!
//! All scanning is done on byte slices for performance; identifiers are ASCII.

/// Returns true if the byte can start a C identifier: [a-zA-Z_].
#[inline]
pub fn is_ident_start(b: u8) -> bool {
    matches!(b, b'a'..=b'z' | b'A'..=b'Z' | b'_')
}

/// Returns true if the byte can continue a C identifier: [a-zA-Z0-9_], and `$` when !asm_mode
/// (in asm_mode, `$` is not part of identifiers so that AT&T assembly `$MACRO` expands MACRO).
#[inline]
pub fn is_ident_cont(b: u8, asm_mode: bool) -> bool {
    if matches!(b, b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'_') {
        return true;
    }
    if b == b'$' && !asm_mode {
        return true;
    }
    false
}

/// Convert ASCII byte slice to &str. Caller must ensure bytes are valid ASCII (0x00-0x7F);
/// passing non-ASCII produces undefined behavior in debug, and invalid UTF-8 in release.
#[inline]
pub fn bytes_to_str(bytes: &[u8]) -> &str {
    // SAFETY: Caller guarantees ASCII. ASCII is valid UTF-8.
    unsafe { std::str::from_utf8_unchecked(bytes) }
}

/// Skip a string literal starting at bytes[i]. Returns the index past the closing `"`.
/// Handles `\"` and `\\` inside the string. Does not advance if bytes[i] != b'"'.
#[inline]
pub fn skip_string_literal(bytes: &[u8], i: usize) -> usize {
    if i >= bytes.len() || bytes[i] != b'"' {
        return i;
    }
    let mut j = i + 1;
    while j < bytes.len() {
        let b = bytes[j];
        if b == b'"' {
            return j + 1;
        }
        if b == b'\\' && j + 1 < bytes.len() {
            j += 2; // skip escaped char
            continue;
        }
        j += 1;
    }
    j
}

/// Skip a character literal starting at bytes[i]. Returns the index past the closing `'`.
/// Handles `\'` and `\\` and escape sequences. Does not advance if bytes[i] != b'\''.
#[inline]
pub fn skip_char_literal(bytes: &[u8], i: usize) -> usize {
    if i >= bytes.len() || bytes[i] != b'\'' {
        return i;
    }
    let mut j = i + 1;
    while j < bytes.len() {
        let b = bytes[j];
        if b == b'\'' {
            return j + 1;
        }
        if b == b'\\' && j + 1 < bytes.len() {
            j += 2;
            continue;
        }
        j += 1;
    }
    j
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_ident_start_correct() {
        assert!(is_ident_start(b'a'));
        assert!(is_ident_start(b'Z'));
        assert!(is_ident_start(b'_'));
        assert!(!is_ident_start(b'0'));
        assert!(!is_ident_start(b'#'));
    }

    #[test]
    fn is_ident_cont_correct() {
        assert!(is_ident_cont(b'$', false));
        assert!(!is_ident_cont(b'$', true));
        assert!(is_ident_cont(b'9', false));
        assert!(is_ident_cont(b'x', true));
    }

    #[test]
    fn bytes_to_str_ascii() {
        let s = b"hello";
        assert_eq!(bytes_to_str(s), "hello");
    }
}
