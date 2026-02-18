//! Conditional compilation support.
//!
//! Implements the conditional stack for tracking `#if`/`#ifdef`/`#elif`/`#else`/`#endif`
//! nesting, and the expression evaluator for `#if` constant expressions.

// Allow dead code for methods kept for API completeness
#![allow(dead_code)]

use super::utils::{bytes_to_str, is_ident_cont, is_ident_start};

/// State of a single conditional block.
#[derive(Debug, Clone)]
struct ConditionalState {
    /// Whether this branch is currently active.
    active: bool,
    /// Whether any branch in this #if/#elif/#else chain has been taken.
    any_taken: bool,
    /// Whether the parent context was active when we entered this conditional.
    parent_active: bool,
}

/// Stack tracking nested conditional compilation directives.
pub struct ConditionalStack {
    stack: Vec<ConditionalState>,
}

impl ConditionalStack {
    pub fn new() -> Self {
        Self { stack: Vec::new() }
    }

    /// Check if the current context is active (all enclosing branches are taken).
    pub fn is_active(&self) -> bool {
        self.stack
            .last()
            .map(|s| s.active && s.parent_active)
            .unwrap_or(true)
    }

    /// Push a new conditional (`#if`, `#ifdef`, `#ifndef`).
    // pf:ensures:conditionals.conditional_stack_push.tracks_parent
    // pf:ensures:conditionals.conditional_stack_push.tracks_taken
    // pf:never:conditionals.conditional_stack_push.never_overflow
    pub fn push(&mut self, condition: bool) {
        let parent_active = self.is_active();
        let active = parent_active && condition;
        self.stack.push(ConditionalState {
            active,
            any_taken: active,
            parent_active,
        });
    }

    /// Flip to an `#elif` branch with a new condition.
    pub fn flip_elif(&mut self, condition: bool) {
        if let Some(state) = self.stack.last_mut() {
            if state.any_taken {
                // A previous branch was taken, so this one is inactive
                state.active = false;
            } else if state.parent_active && condition {
                // No previous branch taken, this condition is true
                state.active = true;
                state.any_taken = true;
            } else {
                state.active = false;
            }
        }
    }

    /// Flip to an `#else` branch.
    pub fn flip_else(&mut self) {
        if let Some(state) = self.stack.last_mut() {
            if state.any_taken {
                // A previous branch was taken, so #else is inactive
                state.active = false;
            } else if state.parent_active {
                // No previous branch taken, #else is active
                state.active = true;
                state.any_taken = true;
            }
        }
    }

    /// Pop a conditional (`#endif`).
    pub fn pop(&mut self) -> bool {
        self.stack.pop().is_some()
    }

    /// Check if the stack is empty (all conditionals have been closed).
    pub fn is_empty(&self) -> bool {
        self.stack.is_empty()
    }

    /// Get the current nesting depth.
    pub fn depth(&self) -> usize {
        self.stack.len()
    }

    /// Push an inactive conditional (for tracking nested #if in inactive branches).
    pub fn push_inactive(&mut self) {
        let parent_active = self.is_active();
        self.stack.push(ConditionalState {
            active: false,
            any_taken: false,
            parent_active,
        });
    }
}

impl Default for ConditionalStack {
    fn default() -> Self {
        Self::new()
    }
}

// pf:requires:conditionals.eval_const_expr.preprocessed expression must have defined() resolved
// pf:ensures:conditionals.eval_const_expr.precedence correct C operator precedence
// pf:ensures:conditionals.eval_const_expr.suffixes U/L/LL suffixes respected
// pf:never:conditionals.eval_const_expr.never_float no floating-point evaluation
/// Evaluate a preprocessor constant expression.
///
/// The expression should have `defined()` and `__has_*()` already resolved to 0/1.
/// Remaining identifiers (except `true`/`false`) are treated as 0 per C standard.
pub fn eval_const_expr(expr: &str) -> i64 {
    let mut parser = ExprParser::new(expr);
    parser.parse_ternary()
}

/// Token type for expression parsing.
#[derive(Debug, Clone, PartialEq)]
enum ExprToken {
    Number(i64, bool), // (value, is_unsigned)
    Char(i64),
    Ident(String),
    LParen,
    RParen,
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Amp,
    Pipe,
    Caret,
    Tilde,
    Bang,
    Less,
    Greater,
    LessLess,
    GreaterGreater,
    LessEqual,
    GreaterEqual,
    EqualEqual,
    BangEqual,
    AmpAmp,
    PipePipe,
    Question,
    Colon,
    Eof,
}

/// Recursive descent parser for preprocessor constant expressions.
struct ExprParser<'a> {
    input: &'a str,
    pos: usize,
    current: ExprToken,
}

impl<'a> ExprParser<'a> {
    fn new(input: &'a str) -> Self {
        let mut parser = Self {
            input,
            pos: 0,
            current: ExprToken::Eof,
        };
        parser.advance();
        parser
    }

    fn advance(&mut self) {
        self.current = self.next_token();
    }

    fn next_token(&mut self) -> ExprToken {
        let bytes = self.input.as_bytes();

        // Skip whitespace
        while self.pos < bytes.len() && bytes[self.pos].is_ascii_whitespace() {
            self.pos += 1;
        }

        if self.pos >= bytes.len() {
            return ExprToken::Eof;
        }

        let b = bytes[self.pos];

        // Character literal
        if b == b'\'' {
            return self.parse_char_literal();
        }

        // Number
        if b.is_ascii_digit() {
            return self.parse_number();
        }

        // Identifier
        if is_ident_start(b) {
            let start = self.pos;
            while self.pos < bytes.len() && is_ident_cont(bytes[self.pos], false) {
                self.pos += 1;
            }
            let ident = bytes_to_str(&bytes[start..self.pos]).to_string();
            return ExprToken::Ident(ident);
        }

        // Operators
        self.pos += 1;
        match b {
            b'(' => ExprToken::LParen,
            b')' => ExprToken::RParen,
            b'+' => ExprToken::Plus,
            b'-' => ExprToken::Minus,
            b'*' => ExprToken::Star,
            b'/' => ExprToken::Slash,
            b'%' => ExprToken::Percent,
            b'~' => ExprToken::Tilde,
            b'?' => ExprToken::Question,
            b':' => ExprToken::Colon,
            b'&' => {
                if self.pos < bytes.len() && bytes[self.pos] == b'&' {
                    self.pos += 1;
                    ExprToken::AmpAmp
                } else {
                    ExprToken::Amp
                }
            }
            b'|' => {
                if self.pos < bytes.len() && bytes[self.pos] == b'|' {
                    self.pos += 1;
                    ExprToken::PipePipe
                } else {
                    ExprToken::Pipe
                }
            }
            b'^' => ExprToken::Caret,
            b'!' => {
                if self.pos < bytes.len() && bytes[self.pos] == b'=' {
                    self.pos += 1;
                    ExprToken::BangEqual
                } else {
                    ExprToken::Bang
                }
            }
            b'<' => {
                if self.pos < bytes.len() && bytes[self.pos] == b'<' {
                    self.pos += 1;
                    ExprToken::LessLess
                } else if self.pos < bytes.len() && bytes[self.pos] == b'=' {
                    self.pos += 1;
                    ExprToken::LessEqual
                } else {
                    ExprToken::Less
                }
            }
            b'>' => {
                if self.pos < bytes.len() && bytes[self.pos] == b'>' {
                    self.pos += 1;
                    ExprToken::GreaterGreater
                } else if self.pos < bytes.len() && bytes[self.pos] == b'=' {
                    self.pos += 1;
                    ExprToken::GreaterEqual
                } else {
                    ExprToken::Greater
                }
            }
            b'=' => {
                if self.pos < bytes.len() && bytes[self.pos] == b'=' {
                    self.pos += 1;
                    ExprToken::EqualEqual
                } else {
                    // Single = is not valid in preprocessor expressions
                    ExprToken::Eof
                }
            }
            _ => ExprToken::Eof,
        }
    }

    fn parse_number(&mut self) -> ExprToken {
        let bytes = self.input.as_bytes();
        let _start = self.pos;
        let mut is_unsigned = false;
        let mut value: u64 = 0;

        // Check for hex or octal
        if self.pos + 1 < bytes.len() && bytes[self.pos] == b'0' {
            if bytes[self.pos + 1] == b'x' || bytes[self.pos + 1] == b'X' {
                // Hex
                self.pos += 2;
                while self.pos < bytes.len() && bytes[self.pos].is_ascii_hexdigit() {
                    let digit = match bytes[self.pos] {
                        b'0'..=b'9' => (bytes[self.pos] - b'0') as u64,
                        b'a'..=b'f' => (bytes[self.pos] - b'a' + 10) as u64,
                        b'A'..=b'F' => (bytes[self.pos] - b'A' + 10) as u64,
                        _ => break,
                    };
                    value = value.wrapping_mul(16).wrapping_add(digit);
                    self.pos += 1;
                }
                // Hex literals that exceed INT64_MAX are implicitly unsigned
                if value > i64::MAX as u64 {
                    is_unsigned = true;
                }
            } else if bytes[self.pos + 1].is_ascii_digit() {
                // Octal
                self.pos += 1;
                while self.pos < bytes.len() && bytes[self.pos] >= b'0' && bytes[self.pos] <= b'7' {
                    value = value
                        .wrapping_mul(8)
                        .wrapping_add((bytes[self.pos] - b'0') as u64);
                    self.pos += 1;
                }
                // Octal literals that exceed INT64_MAX are implicitly unsigned
                if value > i64::MAX as u64 {
                    is_unsigned = true;
                }
            } else {
                // Just 0
                self.pos += 1;
            }
        } else {
            // Decimal
            while self.pos < bytes.len() && bytes[self.pos].is_ascii_digit() {
                value = value
                    .wrapping_mul(10)
                    .wrapping_add((bytes[self.pos] - b'0') as u64);
                self.pos += 1;
            }
        }

        // Parse suffixes
        while self.pos < bytes.len() {
            match bytes[self.pos] {
                b'u' | b'U' => {
                    is_unsigned = true;
                    self.pos += 1;
                }
                b'l' | b'L' => {
                    self.pos += 1;
                    // Check for LL
                    if self.pos < bytes.len()
                        && (bytes[self.pos] == b'l' || bytes[self.pos] == b'L')
                    {
                        self.pos += 1;
                    }
                }
                _ => break,
            }
        }

        ExprToken::Number(value as i64, is_unsigned)
    }

    fn parse_char_literal(&mut self) -> ExprToken {
        let bytes = self.input.as_bytes();
        self.pos += 1; // skip opening '

        let mut value: i64 = 0;

        while self.pos < bytes.len() && bytes[self.pos] != b'\'' {
            if bytes[self.pos] == b'\\' && self.pos + 1 < bytes.len() {
                self.pos += 1;
                let escaped = match bytes[self.pos] {
                    b'n' => b'\n' as i64,
                    b't' => b'\t' as i64,
                    b'r' => b'\r' as i64,
                    b'\\' => b'\\' as i64,
                    b'\'' => b'\'' as i64,
                    b'"' => b'"' as i64,
                    b'0' => 0,
                    b'a' => 7,
                    b'b' => 8,
                    b'f' => 12,
                    b'v' => 11,
                    b'x' => {
                        // Hex escape
                        self.pos += 1;
                        let mut hex_val = 0i64;
                        while self.pos < bytes.len() && bytes[self.pos].is_ascii_hexdigit() {
                            let digit = match bytes[self.pos] {
                                b'0'..=b'9' => (bytes[self.pos] - b'0') as i64,
                                b'a'..=b'f' => (bytes[self.pos] - b'a' + 10) as i64,
                                b'A'..=b'F' => (bytes[self.pos] - b'A' + 10) as i64,
                                _ => break,
                            };
                            hex_val = hex_val * 16 + digit;
                            self.pos += 1;
                        }
                        self.pos -= 1; // will be incremented below
                        hex_val & 0xFF
                    }
                    c if c >= b'0' && c <= b'7' => {
                        // Octal escape
                        let mut oct_val = (c - b'0') as i64;
                        for _ in 0..2 {
                            self.pos += 1;
                            if self.pos < bytes.len()
                                && bytes[self.pos] >= b'0'
                                && bytes[self.pos] <= b'7'
                            {
                                oct_val = oct_val * 8 + (bytes[self.pos] - b'0') as i64;
                            } else {
                                self.pos -= 1;
                                break;
                            }
                        }
                        oct_val & 0xFF
                    }
                    c => c as i64,
                };
                value = (value << 8) | escaped;
            } else {
                value = (value << 8) | bytes[self.pos] as i64;
            }
            self.pos += 1;
        }

        if self.pos < bytes.len() {
            self.pos += 1; // skip closing '
        }

        ExprToken::Char(value)
    }

    // Expression parsing using recursive descent with proper precedence

    fn parse_ternary(&mut self) -> i64 {
        let cond = self.parse_logical_or();

        if self.current == ExprToken::Question {
            self.advance();
            let then_val = self.parse_ternary();
            if self.current == ExprToken::Colon {
                self.advance();
                let else_val = self.parse_ternary();
                if cond != 0 {
                    then_val
                } else {
                    else_val
                }
            } else {
                then_val
            }
        } else {
            cond
        }
    }

    fn parse_logical_or(&mut self) -> i64 {
        let mut left = self.parse_logical_and();

        while self.current == ExprToken::PipePipe {
            self.advance();
            let right = self.parse_logical_and();
            left = if left != 0 || right != 0 { 1 } else { 0 };
        }

        left
    }

    fn parse_logical_and(&mut self) -> i64 {
        let mut left = self.parse_bitwise_or();

        while self.current == ExprToken::AmpAmp {
            self.advance();
            let right = self.parse_bitwise_or();
            left = if left != 0 && right != 0 { 1 } else { 0 };
        }

        left
    }

    fn parse_bitwise_or(&mut self) -> i64 {
        let mut left = self.parse_bitwise_xor();

        while self.current == ExprToken::Pipe {
            self.advance();
            let right = self.parse_bitwise_xor();
            left |= right;
        }

        left
    }

    fn parse_bitwise_xor(&mut self) -> i64 {
        let mut left = self.parse_bitwise_and();

        while self.current == ExprToken::Caret {
            self.advance();
            let right = self.parse_bitwise_and();
            left ^= right;
        }

        left
    }

    fn parse_bitwise_and(&mut self) -> i64 {
        let mut left = self.parse_equality();

        while self.current == ExprToken::Amp {
            self.advance();
            let right = self.parse_equality();
            left &= right;
        }

        left
    }

    fn parse_equality(&mut self) -> i64 {
        let mut left = self.parse_relational();

        loop {
            match self.current {
                ExprToken::EqualEqual => {
                    self.advance();
                    let right = self.parse_relational();
                    left = if left == right { 1 } else { 0 };
                }
                ExprToken::BangEqual => {
                    self.advance();
                    let right = self.parse_relational();
                    left = if left != right { 1 } else { 0 };
                }
                _ => break,
            }
        }

        left
    }

    fn parse_relational(&mut self) -> i64 {
        let mut left = self.parse_shift();

        loop {
            match self.current {
                ExprToken::Less => {
                    self.advance();
                    let right = self.parse_shift();
                    left = if left < right { 1 } else { 0 };
                }
                ExprToken::Greater => {
                    self.advance();
                    let right = self.parse_shift();
                    left = if left > right { 1 } else { 0 };
                }
                ExprToken::LessEqual => {
                    self.advance();
                    let right = self.parse_shift();
                    left = if left <= right { 1 } else { 0 };
                }
                ExprToken::GreaterEqual => {
                    self.advance();
                    let right = self.parse_shift();
                    left = if left >= right { 1 } else { 0 };
                }
                _ => break,
            }
        }

        left
    }

    fn parse_shift(&mut self) -> i64 {
        let mut left = self.parse_additive();

        loop {
            match self.current {
                ExprToken::LessLess => {
                    self.advance();
                    let right = self.parse_additive();
                    left = left.wrapping_shl(right as u32);
                }
                ExprToken::GreaterGreater => {
                    self.advance();
                    let right = self.parse_additive();
                    left = left.wrapping_shr(right as u32);
                }
                _ => break,
            }
        }

        left
    }

    fn parse_additive(&mut self) -> i64 {
        let mut left = self.parse_multiplicative();

        loop {
            match self.current {
                ExprToken::Plus => {
                    self.advance();
                    let right = self.parse_multiplicative();
                    left = left.wrapping_add(right);
                }
                ExprToken::Minus => {
                    self.advance();
                    let right = self.parse_multiplicative();
                    left = left.wrapping_sub(right);
                }
                _ => break,
            }
        }

        left
    }

    fn parse_multiplicative(&mut self) -> i64 {
        let mut left = self.parse_unary();

        loop {
            match self.current {
                ExprToken::Star => {
                    self.advance();
                    let right = self.parse_unary();
                    left = left.wrapping_mul(right);
                }
                ExprToken::Slash => {
                    self.advance();
                    let right = self.parse_unary();
                    if right != 0 {
                        left /= right;
                    }
                }
                ExprToken::Percent => {
                    self.advance();
                    let right = self.parse_unary();
                    if right != 0 {
                        left %= right;
                    }
                }
                _ => break,
            }
        }

        left
    }

    fn parse_unary(&mut self) -> i64 {
        match self.current {
            ExprToken::Bang => {
                self.advance();
                let val = self.parse_unary();
                if val == 0 {
                    1
                } else {
                    0
                }
            }
            ExprToken::Tilde => {
                self.advance();
                let val = self.parse_unary();
                !val
            }
            ExprToken::Plus => {
                self.advance();
                self.parse_unary()
            }
            ExprToken::Minus => {
                self.advance();
                let val = self.parse_unary();
                val.wrapping_neg()
            }
            _ => self.parse_primary(),
        }
    }

    fn parse_primary(&mut self) -> i64 {
        match &self.current {
            ExprToken::Number(val, _) => {
                let v = *val;
                self.advance();
                v
            }
            ExprToken::Char(val) => {
                let v = *val;
                self.advance();
                v
            }
            ExprToken::Ident(name) => {
                let val = match name.as_str() {
                    "true" => 1,
                    "false" => 0,
                    _ => 0, // Unknown identifiers are 0 per C standard
                };
                self.advance();
                val
            }
            ExprToken::LParen => {
                self.advance();
                let val = self.parse_ternary();
                if self.current == ExprToken::RParen {
                    self.advance();
                }
                val
            }
            _ => {
                self.advance();
                0
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_conditional_stack() {
        let mut stack = ConditionalStack::new();
        assert!(stack.is_active());

        // #if 1
        stack.push(true);
        assert!(stack.is_active());

        // #if 0 (nested)
        stack.push(false);
        assert!(!stack.is_active());

        // #endif
        stack.pop();
        assert!(stack.is_active());

        // #endif
        stack.pop();
        assert!(stack.is_active());
    }

    #[test]
    fn test_conditional_elif() {
        let mut stack = ConditionalStack::new();

        // #if 0
        stack.push(false);
        assert!(!stack.is_active());

        // #elif 1
        stack.flip_elif(true);
        assert!(stack.is_active());

        // #elif 1 (should not be taken since previous was)
        stack.flip_elif(true);
        assert!(!stack.is_active());

        // #endif
        stack.pop();
        assert!(stack.is_active());
    }

    #[test]
    fn test_eval_const_expr_basic() {
        assert_eq!(eval_const_expr("1"), 1);
        assert_eq!(eval_const_expr("0"), 0);
        assert_eq!(eval_const_expr("42"), 42);
        assert_eq!(eval_const_expr("0x10"), 16);
        assert_eq!(eval_const_expr("010"), 8);
    }

    #[test]
    fn test_eval_const_expr_arithmetic() {
        assert_eq!(eval_const_expr("1 + 2"), 3);
        assert_eq!(eval_const_expr("5 - 3"), 2);
        assert_eq!(eval_const_expr("2 * 3"), 6);
        assert_eq!(eval_const_expr("10 / 3"), 3);
        assert_eq!(eval_const_expr("10 % 3"), 1);
    }

    #[test]
    fn test_eval_const_expr_precedence() {
        assert_eq!(eval_const_expr("1 + 2 * 3"), 7);
        assert_eq!(eval_const_expr("(1 + 2) * 3"), 9);
        assert_eq!(eval_const_expr("1 || 0 && 0"), 1);
    }

    #[test]
    fn test_eval_const_expr_comparison() {
        assert_eq!(eval_const_expr("1 == 1"), 1);
        assert_eq!(eval_const_expr("1 == 2"), 0);
        assert_eq!(eval_const_expr("1 != 2"), 1);
        assert_eq!(eval_const_expr("1 < 2"), 1);
        assert_eq!(eval_const_expr("2 > 1"), 1);
        assert_eq!(eval_const_expr("1 <= 1"), 1);
        assert_eq!(eval_const_expr("1 >= 2"), 0);
    }

    #[test]
    fn test_eval_const_expr_logical() {
        assert_eq!(eval_const_expr("1 && 1"), 1);
        assert_eq!(eval_const_expr("1 && 0"), 0);
        assert_eq!(eval_const_expr("0 || 1"), 1);
        assert_eq!(eval_const_expr("0 || 0"), 0);
        assert_eq!(eval_const_expr("!0"), 1);
        assert_eq!(eval_const_expr("!1"), 0);
    }

    #[test]
    fn test_eval_const_expr_bitwise() {
        assert_eq!(eval_const_expr("0xFF & 0x0F"), 0x0F);
        assert_eq!(eval_const_expr("0xF0 | 0x0F"), 0xFF);
        assert_eq!(eval_const_expr("0xFF ^ 0x0F"), 0xF0);
        assert_eq!(eval_const_expr("1 << 4"), 16);
        assert_eq!(eval_const_expr("16 >> 2"), 4);
    }

    #[test]
    fn test_eval_const_expr_ternary() {
        assert_eq!(eval_const_expr("1 ? 2 : 3"), 2);
        assert_eq!(eval_const_expr("0 ? 2 : 3"), 3);
    }

    #[test]
    fn test_eval_const_expr_char() {
        assert_eq!(eval_const_expr("'a'"), 97);
        assert_eq!(eval_const_expr("'\\n'"), 10);
        assert_eq!(eval_const_expr("'\\0'"), 0);
    }

    #[test]
    fn test_eval_const_expr_suffixes() {
        assert_eq!(eval_const_expr("1U"), 1);
        assert_eq!(eval_const_expr("1L"), 1);
        assert_eq!(eval_const_expr("1UL"), 1);
        assert_eq!(eval_const_expr("1LL"), 1);
        assert_eq!(eval_const_expr("1ULL"), 1);
    }
}
