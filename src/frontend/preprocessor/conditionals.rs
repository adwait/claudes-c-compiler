//! Conditional compilation: ConditionalStack and #if expression evaluation.

use crate::frontend::preprocessor::utils::{bytes_to_str, skip_char_literal, skip_string_literal};

const MAX_CONDITIONAL_DEPTH: usize = 256;

#[derive(Debug, Clone)]
pub struct ConditionalState {
    pub any_branch_taken: bool,
    pub active: bool,
    pub parent_active: bool,
}

/// Stack for nested #if/#ifdef/#ifndef ... #elif/#else ... #endif.
pub struct ConditionalStack {
    pub stack: Vec<ConditionalState>,
}

impl ConditionalStack {
    pub fn new() -> Self {
        ConditionalStack { stack: Vec::new() }
    }

    pub fn is_active(&self) -> bool {
        self.stack
            .last()
            .map(|s| s.active && s.parent_active)
            .unwrap_or(true)
    }

    pub fn push(&mut self, condition: bool) {
        let parent_active = self.is_active();
        let active = parent_active && condition;
        let any_branch_taken = condition;
        if self.stack.len() >= MAX_CONDITIONAL_DEPTH {
            return;
        }
        self.stack.push(ConditionalState {
            any_branch_taken,
            active,
            parent_active,
        });
    }

    pub fn flip(&mut self, condition: bool) -> bool {
        let top = match self.stack.last_mut() {
            Some(t) => t,
            None => return false,
        };
        if top.any_branch_taken {
            top.active = false;
            false
        } else {
            top.any_branch_taken = true;
            top.active = top.parent_active && condition;
            top.active
        }
    }

    pub fn pop(&mut self) -> bool {
        self.stack.pop().is_some()
    }

    pub fn depth(&self) -> usize {
        self.stack.len()
    }
}

/// Token for #if expression (integer literal, operator, etc.)
#[derive(Debug, Clone)]
pub enum ExprToken {
    Num(i64),
    Op(String),
}

/// Tokenize #if expression into numbers and operators (no floats).
pub fn tokenize_const_expr(expr: &str) -> Vec<ExprToken> {
    let bytes = expr.as_bytes();
    let mut tokens = Vec::new();
    let mut i = 0;

    while i < bytes.len() {
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        if bytes[i] == b'"' {
            i = skip_string_literal(bytes, i);
            continue;
        }
        if bytes[i] == b'\'' {
            let start = i;
            i = skip_char_literal(bytes, i);
            if let Ok(n) = parse_char_literal(bytes_to_str(&bytes[start..i])) {
                tokens.push(ExprToken::Num(n));
            }
            continue;
        }
        if bytes[i].is_ascii_digit() || (bytes[i] == b'0' && i + 1 < bytes.len() && (bytes[i + 1] == b'x' || bytes[i + 1] == b'X' || (bytes[i + 1] >= b'0' && bytes[i + 1] <= b'7'))) {
            let start = i;
            skip_number(bytes, &mut i);
            if let Ok(n) = parse_number(bytes_to_str(&bytes[start..i])) {
                tokens.push(ExprToken::Num(n));
            }
            continue;
        }
        if is_ident_start(bytes[i]) {
            let start = i;
            while i < bytes.len() && (is_ident_start(bytes[i]) || (i > start && is_ident_cont(bytes[i], false))) {
                i += 1;
            }
            tokens.push(ExprToken::Op(bytes_to_str(&bytes[start..i]).to_string()));
            continue;
        }
        if bytes[i] == b'?' || bytes[i] == b':' || bytes[i] == b'!' || bytes[i] == b'~' || bytes[i] == b'+' || bytes[i] == b'-' || bytes[i] == b'*' || bytes[i] == b'/' || bytes[i] == b'%' || bytes[i] == b'&' || bytes[i] == b'|' || bytes[i] == b'^' || bytes[i] == b'(' || bytes[i] == b')' {
            let start = i;
            if i + 1 < bytes.len() {
                let two = (bytes[i], bytes[i + 1]);
                match two {
                    (b'<', b'<') | (b'>', b'>') | (b'=', b'=') | (b'!', b'=') | (b'<', b'=') | (b'>', b'=') | (b'&', b'&') | (b'|', b'|') => {
                        i += 2;
                        tokens.push(ExprToken::Op(bytes_to_str(&bytes[start..i]).to_string()));
                        continue;
                    }
                    _ => {}
                }
            }
            i += 1;
            tokens.push(ExprToken::Op(bytes_to_str(&bytes[start..i]).to_string()));
            continue;
        }
        i += 1;
    }
    tokens
}

fn is_ident_start(b: u8) -> bool {
    matches!(b, b'a'..=b'z' | b'A'..=b'Z' | b'_')
}

fn is_ident_cont(b: u8, _asm: bool) -> bool {
    matches!(b, b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'_')
}

fn skip_number(bytes: &[u8], i: &mut usize) {
    if *i >= bytes.len() {
        return;
    }
    if *i + 1 < bytes.len() && bytes[*i] == b'0' && (bytes[*i + 1] == b'x' || bytes[*i + 1] == b'X') {
        *i += 2;
        while *i < bytes.len() && bytes[*i].is_ascii_hexdigit() {
            *i += 1;
        }
        while *i < bytes.len() && (bytes[*i] == b'u' || bytes[*i] == b'U' || bytes[*i] == b'l' || bytes[*i] == b'L') {
            *i += 1;
        }
        return;
    }
    if bytes[*i] == b'0' {
        *i += 1;
        while *i < bytes.len() && (bytes[*i] >= b'0' && bytes[*i] <= b'7') {
            *i += 1;
        }
        while *i < bytes.len() && (bytes[*i] == b'u' || bytes[*i] == b'U' || bytes[*i] == b'l' || bytes[*i] == b'L') {
            *i += 1;
        }
        return;
    }
    while *i < bytes.len() && bytes[*i].is_ascii_digit() {
        *i += 1;
    }
    while *i < bytes.len() && (bytes[*i] == b'u' || bytes[*i] == b'U' || bytes[*i] == b'l' || bytes[*i] == b'L') {
        *i += 1;
    }
}

fn parse_number(s: &str) -> Result<i64, ()> {
    let s = s.trim();
    let (s, negative) = if s.starts_with('-') {
        (&s[1..], true)
    } else {
        (s, false)
    };
    let num = if s.starts_with("0x") || s.starts_with("0X") {
        let end = s.find(|c: char| c == 'u' || c == 'U' || c == 'l' || c == 'L').unwrap_or(s.len());
        i64::from_str_radix(&s[2..end], 16).map_err(|_| ())?
    } else if s.starts_with('0') && s.len() > 1 && s.as_bytes()[1] >= b'0' && s.as_bytes()[1] <= b'7' {
        let end = s.find(|c: char| c == 'u' || c == 'U' || c == 'l' || c == 'L').unwrap_or(s.len());
        i64::from_str_radix(&s[1..end], 8).map_err(|_| ())?
    } else {
        let end = s.find(|c: char| c == 'u' || c == 'U' || c == 'l' || c == 'L').unwrap_or(s.len());
        s[..end].parse::<i64>().map_err(|_| ())?
    };
    Ok(if negative { -num } else { num })
}

fn parse_char_literal(s: &str) -> Result<i64, ()> {
    let s = s.trim();
    if !s.starts_with('\'') || !s.ends_with('\'') {
        return Err(());
    }
    let inner = &s[1..s.len() - 1];
    if inner.is_empty() {
        return Err(());
    }
    let mut i = 0;
    let chars: Vec<u8> = inner.bytes().collect();
    if chars[i] == b'\\' && i + 1 < chars.len() {
        i += 1;
        let c = match chars[i] {
            b'n' => b'\n',
            b't' => b'\t',
            b'r' => b'\r',
            b'0' => 0,
            b'\\' => b'\\',
            b'\'' => b'\'',
            b'x' | b'X' => {
                i += 1;
                let mut hex = 0u32;
                while i < chars.len() && chars[i].is_ascii_hexdigit() {
                    hex = hex * 16 + chars[i].to_ascii_hexdigit().unwrap_or(0) as u32;
                    i += 1;
                }
                return Ok(hex as i64);
            }
            b'0'..=b'7' => {
                let mut oct = (chars[i] - b'0') as u32;
                i += 1;
                for _ in 0..2 {
                    if i < chars.len() && chars[i] >= b'0' && chars[i] <= b'7' {
                        oct = oct * 8 + (chars[i] - b'0') as u32;
                        i += 1;
                    }
                }
                return Ok(oct as i64);
            }
            _ => chars[i],
        };
        return Ok(c as i64);
    }
    Ok(chars[0] as i64)
}

trait AsciiHex {
    fn to_ascii_hexdigit(self) -> Option<u8>;
}
impl AsciiHex for u8 {
    fn to_ascii_hexdigit(self) -> Option<u8> {
        match self {
            b'0'..=b'9' => Some(self - b'0'),
            b'a'..=b'f' => Some(self - b'a' + 10),
            b'A'..=b'F' => Some(self - b'A' + 10),
            _ => None,
        }
    }
}

/// Evaluate constant expression (after defined/__has_* resolved and idents replaced with 0).
pub fn eval_const_expr(expr: &str) -> i64 {
    let tokens = tokenize_const_expr(expr);
    let mut pos = 0;
    parse_ternary(&tokens, &mut pos).unwrap_or(0)
}

fn parse_ternary(tokens: &[ExprToken], pos: &mut usize) -> Option<i64> {
    let cond = parse_logical_or(tokens, pos)?;
    if *pos < tokens.len() {
        if let ExprToken::Op(s) = &tokens[*pos] {
            if s == "?" {
                *pos += 1;
                let then_v = parse_ternary(tokens, pos)?;
                if *pos < tokens.len() {
                    if let ExprToken::Op(s) = &tokens[*pos] {
                        if s == ":" {
                            *pos += 1;
                            let else_v = parse_ternary(tokens, pos)?;
                            return Some(if cond != 0 { then_v } else { else_v });
                        }
                    }
                }
            }
        }
    }
    Some(cond)
}

fn parse_logical_or(tokens: &[ExprToken], pos: &mut usize) -> Option<i64> {
    let mut v = parse_logical_and(tokens, pos)?;
    while *pos < tokens.len() {
        if let ExprToken::Op(s) = &tokens[*pos] {
            if s == "||" {
                *pos += 1;
                let r = parse_logical_and(tokens, pos)?;
                v = if v != 0 || r != 0 { 1 } else { 0 };
                continue;
            }
        }
        break;
    }
    Some(v)
}

fn parse_logical_and(tokens: &[ExprToken], pos: &mut usize) -> Option<i64> {
    let mut v = parse_bitwise_or(tokens, pos)?;
    while *pos < tokens.len() {
        if let ExprToken::Op(s) = &tokens[*pos] {
            if s == "&&" {
                *pos += 1;
                let r = parse_bitwise_or(tokens, pos)?;
                v = if v != 0 && r != 0 { 1 } else { 0 };
                continue;
            }
        }
        break;
    }
    Some(v)
}

fn parse_bitwise_or(tokens: &[ExprToken], pos: &mut usize) -> Option<i64> {
    let mut v = parse_bitwise_xor(tokens, pos)?;
    while *pos < tokens.len() {
        if let ExprToken::Op(s) = &tokens[*pos] {
            if s == "|" {
                *pos += 1;
                let r = parse_bitwise_xor(tokens, pos)?;
                v = v | r;
                continue;
            }
        }
        break;
    }
    Some(v)
}

fn parse_bitwise_xor(tokens: &[ExprToken], pos: &mut usize) -> Option<i64> {
    let mut v = parse_bitwise_and(tokens, pos)?;
    while *pos < tokens.len() {
        if let ExprToken::Op(s) = &tokens[*pos] {
            if s == "^" {
                *pos += 1;
                let r = parse_bitwise_and(tokens, pos)?;
                v = v ^ r;
                continue;
            }
        }
        break;
    }
    Some(v)
}

fn parse_bitwise_and(tokens: &[ExprToken], pos: &mut usize) -> Option<i64> {
    let mut v = parse_equality(tokens, pos)?;
    while *pos < tokens.len() {
        if let ExprToken::Op(s) = &tokens[*pos] {
            if s == "&" {
                *pos += 1;
                let r = parse_equality(tokens, pos)?;
                v = v & r;
                continue;
            }
        }
        break;
    }
    Some(v)
}

fn parse_equality(tokens: &[ExprToken], pos: &mut usize) -> Option<i64> {
    let mut v = parse_relational(tokens, pos)?;
    while *pos < tokens.len() {
        if let ExprToken::Op(s) = &tokens[*pos] {
            if s == "==" {
                *pos += 1;
                let r = parse_relational(tokens, pos)?;
                v = if v == r { 1 } else { 0 };
                continue;
            }
            if s == "!=" {
                *pos += 1;
                let r = parse_relational(tokens, pos)?;
                v = if v != r { 1 } else { 0 };
                continue;
            }
        }
        break;
    }
    Some(v)
}

fn parse_relational(tokens: &[ExprToken], pos: &mut usize) -> Option<i64> {
    let mut v = parse_shift(tokens, pos)?;
    while *pos < tokens.len() {
        if let ExprToken::Op(s) = &tokens[*pos] {
            let r = match s.as_str() {
                "<" => {
                    *pos += 1;
                    parse_shift(tokens, pos)?
                }
                ">" => {
                    *pos += 1;
                    parse_shift(tokens, pos)?
                }
                "<=" => {
                    *pos += 1;
                    parse_shift(tokens, pos)?
                }
                ">=" => {
                    *pos += 1;
                    parse_shift(tokens, pos)?
                }
                _ => break,
            };
            v = match s.as_str() {
                "<" => if v < r { 1 } else { 0 },
                ">" => if v > r { 1 } else { 0 },
                "<=" => if v <= r { 1 } else { 0 },
                ">=" => if v >= r { 1 } else { 0 },
                _ => v,
            };
            continue;
        }
        break;
    }
    Some(v)
}

fn parse_shift(tokens: &[ExprToken], pos: &mut usize) -> Option<i64> {
    let mut v = parse_additive(tokens, pos)?;
    while *pos < tokens.len() {
        if let ExprToken::Op(s) = &tokens[*pos] {
            if s == "<<" {
                *pos += 1;
                let r = parse_additive(tokens, pos)?;
                v = v.checked_shl(r as u32).unwrap_or(0);
                continue;
            }
            if s == ">>" {
                *pos += 1;
                let r = parse_additive(tokens, pos)?;
                v = v.checked_shr(r as u32).unwrap_or(v);
                continue;
            }
        }
        break;
    }
    Some(v)
}

fn parse_additive(tokens: &[ExprToken], pos: &mut usize) -> Option<i64> {
    let mut v = parse_multiplicative(tokens, pos)?;
    while *pos < tokens.len() {
        if let ExprToken::Op(s) = &tokens[*pos] {
            if s == "+" {
                *pos += 1;
                v = v.checked_add(parse_multiplicative(tokens, pos)?)?;
                continue;
            }
            if s == "-" {
                *pos += 1;
                v = v.checked_sub(parse_multiplicative(tokens, pos)?)?;
                continue;
            }
        }
        break;
    }
    Some(v)
}

fn parse_multiplicative(tokens: &[ExprToken], pos: &mut usize) -> Option<i64> {
    let mut v = parse_unary(tokens, pos)?;
    while *pos < tokens.len() {
        if let ExprToken::Op(s) = &tokens[*pos] {
            if s == "*" {
                *pos += 1;
                v = v.checked_mul(parse_unary(tokens, pos)?)?;
                continue;
            }
            if s == "/" {
                *pos += 1;
                let r = parse_unary(tokens, pos)?;
                v = if r == 0 { 0 } else { v / r };
                continue;
            }
            if s == "%" {
                *pos += 1;
                let r = parse_unary(tokens, pos)?;
                v = if r == 0 { 0 } else { v % r };
                continue;
            }
        }
        break;
    }
    Some(v)
}

fn parse_unary(tokens: &[ExprToken], pos: &mut usize) -> Option<i64> {
    if *pos >= tokens.len() {
        return None;
    }
    if let ExprToken::Op(s) = &tokens[*pos] {
        if s == "!" {
            *pos += 1;
            let v = parse_unary(tokens, pos)?;
            return Some(if v == 0 { 1 } else { 0 });
        }
        if s == "~" {
            *pos += 1;
            let v = parse_unary(tokens, pos)?;
            return Some(!v);
        }
        if s == "+" {
            *pos += 1;
            return parse_unary(tokens, pos);
        }
        if s == "-" {
            *pos += 1;
            let v = parse_unary(tokens, pos)?;
            return Some(-v);
        }
    }
    parse_primary(tokens, pos)
}

fn parse_primary(tokens: &[ExprToken], pos: &mut usize) -> Option<i64> {
    if *pos >= tokens.len() {
        return None;
    }
    match &tokens[*pos] {
        ExprToken::Num(n) => {
            *pos += 1;
            Some(*n)
        }
        ExprToken::Op(s) => {
            if s == "(" {
                *pos += 1;
                let v = parse_ternary(tokens, pos)?;
                if *pos < tokens.len() {
                    if let ExprToken::Op(t) = &tokens[*pos] {
                        if t == ")" {
                            *pos += 1;
                            return Some(v);
                        }
                    }
                }
                None
            } else {
                *pos += 1;
                Some(0)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eval_precedence() {
        assert_eq!(eval_const_expr("1+2*3"), 7);
    }

    #[test]
    fn eval_conditional() {
        assert_eq!(eval_const_expr("1 ? 10 : 20"), 10);
        assert_eq!(eval_const_expr("0 ? 10 : 20"), 20);
    }
}
