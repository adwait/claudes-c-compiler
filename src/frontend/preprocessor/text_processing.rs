//! Low-level text transformations: line splicing, comment stripping, LineMap.

use std::borrow::Cow;

use crate::frontend::preprocessor::utils::{skip_char_literal, skip_string_literal};

/// Maps output line numbers to original line numbers after block comment stripping.
/// Used so diagnostics can report the correct source line.
#[derive(Debug, Default, Clone)]
pub struct LineMap {
    /// For each output line (0-based index), the original 1-based line number.
    pub output_to_orig: Vec<u32>,
}

/// Join continued lines: remove backslash-newline sequences (phase 2).
/// Returns Cow::Borrowed(source) when no backslash-newline is present.
pub fn join_continued_lines(source: &str) -> Cow<str> {
    let bytes = source.as_bytes();
    if !bytes.windows(2).any(|w| w[0] == b'\\' && w[1] == b'\n') {
        return Cow::Borrowed(source);
    }
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if i + 1 < bytes.len() && bytes[i] == b'\\' && bytes[i + 1] == b'\n' {
            i += 2; // skip \ and \n
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    Cow::Owned(String::from_utf8(out).unwrap())
}

/// Strip block comments /* ... */, replacing with a single space (C11 phase 3).
/// Never strips inside string or character literals.
/// Returns (stripped_text, line_map). LineMap maps output line indices to original line numbers.
pub fn strip_block_comments(source: &str) -> (Cow<str>, LineMap) {
    let bytes = source.as_bytes();
    let mut has_comment = false;
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'"' {
            i = skip_string_literal(bytes, i);
            continue;
        }
        if bytes[i] == b'\'' {
            i = skip_char_literal(bytes, i);
            continue;
        }
        if i + 1 < bytes.len() && bytes[i] == b'/' && bytes[i + 1] == b'*' {
            has_comment = true;
            break;
        }
        i += 1;
    }
    if !has_comment {
        return (Cow::Borrowed(source), LineMap::default());
    }

    let mut out = Vec::with_capacity(bytes.len());
    let mut line_map = LineMap::default();
    let mut out_line: u32 = 1;
    let mut orig_line: u32 = 1;
    let mut i = 0;

    while i < bytes.len() {
        if bytes[i] == b'"' {
            let start = i;
            i = skip_string_literal(bytes, i);
            out.extend_from_slice(&bytes[start..i]);
            for &b in &bytes[start..i] {
                if b == b'\n' {
                    orig_line += 1;
                    out_line += 1;
                }
            }
            continue;
        }
        if bytes[i] == b'\'' {
            let start = i;
            i = skip_char_literal(bytes, i);
            out.extend_from_slice(&bytes[start..i]);
            for &b in &bytes[start..i] {
                if b == b'\n' {
                    orig_line += 1;
                    out_line += 1;
                }
            }
            continue;
        }
        if i + 1 < bytes.len() && bytes[i] == b'/' && bytes[i + 1] == b'*' {
            i += 2;
            let mut need_space = true;
            while i + 1 < bytes.len() {
                if bytes[i] == b'*' && bytes[i + 1] == b'/' {
                    i += 2;
                    if need_space {
                        out.push(b' ');
                        line_map.output_to_orig.push(orig_line);
                        out_line += 1;
                    }
                    break;
                }
                if bytes[i] == b'\n' {
                    orig_line += 1;
                }
                i += 1;
            }
            continue;
        }
        let b = bytes[i];
        out.push(b);
        if b == b'\n' {
            line_map.output_to_orig.push(orig_line);
            orig_line += 1;
            out_line += 1;
        }
        i += 1;
    }

    if line_map.output_to_orig.is_empty() && !out.is_empty() {
        line_map.output_to_orig.push(1);
    }
    (Cow::Owned(String::from_utf8(out).unwrap()), line_map)
}

/// Strip // line comment. Does not strip inside string literals.
/// Returns Cow::Borrowed when no // found on the line (outside strings).
pub fn strip_line_comment(line: &str) -> Cow<str> {
    let bytes = line.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'"' {
            i = skip_string_literal(bytes, i);
            continue;
        }
        if bytes[i] == b'\'' {
            i = skip_char_literal(bytes, i);
            continue;
        }
        if i + 1 < bytes.len() && bytes[i] == b'/' && bytes[i + 1] == b'/' {
            let trimmed = line[..i].trim_end();
            if trimmed.as_ptr() as *const _ == line.as_ptr() as *const _ && trimmed.len() == line.len() {
                return Cow::Borrowed(line);
            }
            return Cow::Owned(trimmed.to_string());
        }
        i += 1;
    }
    Cow::Borrowed(line)
}

/// True if the line has more '(' than ')' (for multi-line macro argument accumulation).
/// String and character literals are skipped.
pub fn has_unbalanced_parens(line: &str) -> bool {
    let bytes = line.as_bytes();
    let mut depth = 0i32;
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'"' {
            i = skip_string_literal(bytes, i);
            continue;
        }
        if bytes[i] == b'\'' {
            i = skip_char_literal(bytes, i);
            continue;
        }
        if bytes[i] == b'(' {
            depth += 1;
        } else if bytes[i] == b')' {
            depth -= 1;
        }
        i += 1;
    }
    depth > 0
}

/// Split the first word from the rest. Treats '(' as a word boundary (so "#define FOO("
/// yields ("define", "FOO(") for directive parsing). Trims leading whitespace first.
pub fn split_first_word(line: &str) -> (Option<&str>, &str) {
    let rest = line.trim_start();
    if rest.is_empty() {
        return (None, rest);
    }
    let mut end = 0;
    let bytes = rest.as_bytes();
    if bytes[0] == b'#' {
        end = 1;
        while end < bytes.len() && (bytes[end] == b' ' || bytes[end] == b'\t') {
            end += 1;
        }
    }
    let word_start = end;
    while end < bytes.len() {
        let b = bytes[end];
        if b == b' ' || b == b'\t' || b == b'(' {
            break;
        }
        end += 1;
    }
    let word = &rest[word_start..end];
    let rest = rest[end..].trim_start();
    if word.is_empty() {
        (None, rest)
    } else {
        (Some(word), rest)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn join_continued_lines_removes_backslash_newline() {
        let s = "a\\\nb";
        let r = join_continued_lines(s);
        assert!(matches!(r, Cow::Owned(_)));
        assert_eq!(r.as_ref(), "ab");
    }

    #[test]
    fn join_continued_lines_borrowed_when_no_continuation() {
        let s = "no continuation";
        let r = join_continued_lines(s);
        assert!(matches!(r, Cow::Borrowed(_)));
        assert_eq!(r.as_ref(), s);
    }

    #[test]
    fn strip_block_comments_replaced_with_space() {
        let (r, _) = strip_block_comments("a /* comment */ b");
        assert_eq!(r.as_ref(), "a   b");
    }

    #[test]
    fn strip_line_comment_removes_comment() {
        let r = strip_line_comment("int x; // comment");
        assert_eq!(r.as_ref(), "int x; ");
    }

    #[test]
    fn has_unbalanced_parens() {
        assert!(has_unbalanced_parens("foo(bar, baz"));
        assert!(!has_unbalanced_parens("foo(bar)"));
    }

    #[test]
    fn split_first_word_directive() {
        let (word, rest) = split_first_word("#define X 1");
        assert_eq!(word, Some("define"));
        assert_eq!(rest, "X 1");
    }
}
