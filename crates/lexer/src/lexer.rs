use crate::error::{LexError, LexErrorKind};
use crate::tokens::{Keyword, NumberLiteral, Span, Token, TokenKind};

pub fn lex(input: &str) -> Result<Vec<Token>, LexError> {
    Lexer::new(input).run()
}

struct Lexer<'a> {
    input: &'a str,
    pos: usize,
    tokens: Vec<Token>,
    indent_stack: Vec<usize>,
    line_start: bool,
    pending_indent: Option<(usize, Span)>,
}

impl<'a> Lexer<'a> {
    fn new(input: &'a str) -> Self {
        Self {
            input,
            pos: 0,
            tokens: Vec::new(),
            indent_stack: vec![0],
            line_start: true,
            pending_indent: None,
        }
    }

    fn run(mut self) -> Result<Vec<Token>, LexError> {
        loop {
            if self.line_start { self.capture_pending_indent()?; }
            let Some(ch) = self.peek_char() else { break };
            match ch {
                '\r' => {
                    let start = self.pos; self.advance_char();
                    if self.peek_char() == Some('\n') { self.advance_char(); }
                    self.emit_newline(start, self.pos);
                }
                '\n' => { let start = self.pos; self.advance_char(); self.emit_newline(start, self.pos); }
                ' ' if !self.line_start => { self.advance_char(); }
                ' ' if self.line_start => { self.advance_char(); }
                '\t' => { let span = Span::new(self.pos, self.pos + 1); return Err(self.error(LexErrorKind::UnexpectedTab, span)); }
                '/' => {
                    if self.peek_next() == Some('/') { self.skip_line_comment(); }
                    else if self.peek_next() == Some('*') { self.skip_block_comment()?; }
                    else { self.flush_pending_indent()?; let span = self.consume_single(); self.push_token(TokenKind::Slash, span); }
                }
                '&' => {
                    self.flush_pending_indent()?;
                    if self.peek_next() == Some('&') { let start = self.pos; self.advance_char(); self.advance_char(); let span = Span::new(start, self.pos); self.push_token(TokenKind::AndAnd, span); }
                    else { let span = Span::new(self.pos, self.pos + 1); return Err(self.error(LexErrorKind::UnexpectedCharacter('&'), span)); }
                }
                '|' => {
                    self.flush_pending_indent()?;
                    if self.peek_next() == Some('|') { let start = self.pos; self.advance_char(); self.advance_char(); let span = Span::new(start, self.pos); self.push_token(TokenKind::OrOr, span); }
                    else { let span = Span::new(self.pos, self.pos + 1); return Err(self.error(LexErrorKind::UnexpectedCharacter('|'), span)); }
                }
                '@' => { self.flush_pending_indent()?; let span = self.consume_single(); self.push_token(TokenKind::At, span); }
                '>' => {
                    let is_reply_pos = self.line_start; self.flush_pending_indent()?;
                    if self.peek_next() == Some('=') { let start = self.pos; self.advance_char(); self.advance_char(); let span = Span::new(start, self.pos); self.push_token(TokenKind::GreaterEq, span); }
                    else if is_reply_pos { let span = self.consume_single(); self.push_token(TokenKind::Reply, span); }
                    else { let span = self.consume_single(); self.push_token(TokenKind::Greater, span); }
                }
                '<' => { self.flush_pending_indent()?; if self.peek_next() == Some('=') { let start = self.pos; self.advance_char(); self.advance_char(); let span = Span::new(start, self.pos); self.push_token(TokenKind::LessEq, span); } else { let span = self.consume_single(); self.push_token(TokenKind::Less, span); } }
                ':' => { self.flush_pending_indent()?; let span = self.consume_single(); self.push_token(TokenKind::Colon, span); }
                ',' => { self.flush_pending_indent()?; let span = self.consume_single(); self.push_token(TokenKind::Comma, span); }
                '.' => { self.flush_pending_indent()?; let span = self.consume_single(); self.push_token(TokenKind::Dot, span); }
                '#' => { self.flush_pending_indent()?; let span = self.consume_single(); self.push_token(TokenKind::Hash, span); }
                '(' => { self.flush_pending_indent()?; let span = self.consume_single(); self.push_token(TokenKind::LParen, span); }
                ')' => { self.flush_pending_indent()?; let span = self.consume_single(); self.push_token(TokenKind::RParen, span); }
                '{' => { self.flush_pending_indent()?; let span = self.consume_single(); self.push_token(TokenKind::LBrace, span); }
                '}' => { self.flush_pending_indent()?; let span = self.consume_single(); self.push_token(TokenKind::RBrace, span); }
                '[' => { self.flush_pending_indent()?; let span = self.consume_single(); self.push_token(TokenKind::LBracket, span); }
                ']' => { self.flush_pending_indent()?; let span = self.consume_single(); self.push_token(TokenKind::RBracket, span); }
                '+' => { self.flush_pending_indent()?; let span = self.consume_single(); self.push_token(TokenKind::Plus, span); }
                '*' => { self.flush_pending_indent()?; let span = self.consume_single(); self.push_token(TokenKind::Star, span); }
                '%' => { self.flush_pending_indent()?; let span = self.consume_single(); self.push_token(TokenKind::Percent, span); }
                '=' => { self.flush_pending_indent()?; if self.peek_next() == Some('=') { let start = self.pos; self.advance_char(); self.advance_char(); let span = Span::new(start, self.pos); self.push_token(TokenKind::EqEq, span); } else { let span = self.consume_single(); self.push_token(TokenKind::Equals, span); } }
                '-' => {
                    self.flush_pending_indent()?;
                    if self.peek_next() == Some('>') { let start = self.pos; self.advance_char(); self.advance_char(); if self.peek_char() == Some('>') { self.advance_char(); let span = Span::new(start, self.pos); self.push_token(TokenKind::ThickArrow, span); } else { let span = Span::new(start, self.pos); self.push_token(TokenKind::ThinArrow, span); } }
                    else { let span = self.consume_single(); self.push_token(TokenKind::Minus, span); }
                }
                '!' => { self.flush_pending_indent()?; if self.peek_next() == Some('=') { let start = self.pos; self.advance_char(); self.advance_char(); let span = Span::new(start, self.pos); self.push_token(TokenKind::NotEq, span); } else { let span = self.consume_single(); self.push_token(TokenKind::Bang, span); } }
                '"' => { self.flush_pending_indent()?; self.lex_string()?; }
                ch if ch.is_ascii_digit() => { self.flush_pending_indent()?; self.lex_number()?; }
                ch if is_identifier_start(ch) => { self.flush_pending_indent()?; self.lex_identifier()?; }
                ch => { let span = Span::new(self.pos, self.pos + ch.len_utf8()); return Err(self.error(LexErrorKind::UnexpectedCharacter(ch), span)); }
            }
        }
        self.pending_indent = None;
        while self.indent_stack.len() > 1 {
            let last = self.indent_stack.pop().unwrap();
            let span = Span::new(self.pos, self.pos);
            self.push_token(TokenKind::Dedent(last), span);
        }
        let eof_span = Span::new(self.pos, self.pos);
        self.push_token(TokenKind::Eof, eof_span);
        Ok(self.tokens)
    }

    fn capture_pending_indent(&mut self) -> Result<(), LexError> {
        if self.pending_indent.is_some() { return Ok(()); }
        let start = self.pos; let mut width = 0usize;
        while let Some(' ') = self.peek_char() { self.advance_char(); width += 1; }
        if let Some('\t') = self.peek_char() { let span = Span::new(self.pos, self.pos + 1); return Err(self.error(LexErrorKind::UnexpectedTab, span)); }
        let end = self.pos; self.pending_indent = Some((width, Span::new(start, end)));
        Ok(())
    }

    fn flush_pending_indent(&mut self) -> Result<(), LexError> {
        if let Some((width, span)) = self.pending_indent.take() {
            let current = *self.indent_stack.last().unwrap();
            if width > current { self.indent_stack.push(width); self.push_token(TokenKind::Indent(width), span); }
            else if width < current {
                let mut expected = Vec::new();
                while let Some(&top) = self.indent_stack.last() {
                    if top > width { let popped = self.indent_stack.pop().unwrap(); self.push_token(TokenKind::Dedent(popped), span); expected.push(top); }
                    else { break; }
                }
                let new_current = *self.indent_stack.last().unwrap();
                if new_current != width {
                    expected.push(new_current); expected.sort(); expected.dedup();
                    let kind = LexErrorKind::InconsistentIndentation { expected, found: width };
                    return Err(self.error(kind, span));
                }
            }
            self.line_start = false;
        }
        Ok(())
    }

    fn emit_newline(&mut self, start: usize, end: usize) {
        self.pending_indent = None; let span = Span::new(start, end); self.push_token(TokenKind::Newline, span); self.line_start = true;
    }

    fn skip_line_comment(&mut self) {
        while let Some(ch) = self.peek_char() { if ch == '\n' { break; } self.advance_char(); }
    }

    fn skip_block_comment(&mut self) -> Result<(), LexError> {
        let start = self.pos; self.advance_char(); self.advance_char();
        while let Some(ch) = self.peek_char() { if ch == '*' && self.peek_next() == Some('/') { self.advance_char(); self.advance_char(); return Ok(()); } self.advance_char(); }
        Err(self.error(LexErrorKind::UnterminatedBlockComment, Span::new(start, self.pos)))
    }

    fn lex_string(&mut self) -> Result<(), LexError> {
        let start = self.pos; self.advance_char(); let mut value = String::new();
        while let Some(ch) = self.peek_char() {
            match ch {
                '"' => { self.advance_char(); let span = Span::new(start, self.pos); self.push_token(TokenKind::StringLiteral(value), span); return Ok(()); }
                '\\' => { self.advance_char(); let esc = match self.peek_char() { Some('"') => '"', Some('\\') => '\\', Some('n') => '\n', Some('r') => '\r', Some('t') => '\t', Some('0') => '\0', Some(other) => { let span = Span::new(self.pos, self.pos + 1); return Err(self.error(LexErrorKind::InvalidEscape(other), span)); }, None => { return Err(self.error(LexErrorKind::UnterminatedString, Span::new(start, self.pos))); } }; value.push(esc); self.advance_char(); }
                '\n' | '\r' => { return Err(self.error(LexErrorKind::UnterminatedString, Span::new(start, self.pos))); }
                other => { value.push(other); self.advance_char(); }
            }
        }
        Err(self.error(LexErrorKind::UnterminatedString, Span::new(start, self.pos)))
    }

    fn lex_number(&mut self) -> Result<(), LexError> {
        let start = self.pos; let mut has_dot = false; while let Some(ch) = self.peek_char() { match ch { '0'..='9' => { self.advance_char(); }, '.' if !has_dot && self.peek_next().map(|c| c.is_ascii_digit()).unwrap_or(false) => { has_dot = true; self.advance_char(); }, _ => break } }
        let end = self.pos; let literal = &self.input[start..end];
        let kind = if has_dot { NumberLiteral::Float(literal.to_string()) } else { NumberLiteral::Int(literal.to_string()) };
        let span = Span::new(start, end); self.push_token(TokenKind::NumberLiteral(kind), span); Ok(())
    }

    fn lex_identifier(&mut self) -> Result<(), LexError> {
        let start = self.pos; self.advance_char(); while let Some(ch) = self.peek_char() { if is_identifier_continue(ch) { self.advance_char(); } else { break; } }
        let end = self.pos; let text = &self.input[start..end];
        let kind = match text {
            "true" => TokenKind::BooleanLiteral(true),
            "false" => TokenKind::BooleanLiteral(false),
            _ => match keyword_from_str(text) { Some(keyword) => TokenKind::Keyword(keyword), None => TokenKind::Identifier(text.to_string()) },
        };
        let span = Span::new(start, end); self.push_token(kind, span); Ok(())
    }

    fn push_token(&mut self, kind: TokenKind, span: Span) { self.tokens.push(Token { kind, span }); }
    fn error(&self, kind: LexErrorKind, span: Span) -> LexError { LexError { kind, span } }
    fn peek_char(&self) -> Option<char> { self.input[self.pos..].chars().next() }
    fn peek_next(&self) -> Option<char> { let mut iter = self.input[self.pos..].chars(); iter.next()?; iter.next() }
    fn peek_after(&self, offset: usize) -> Option<char> { let index = self.pos + offset; if index >= self.input.len() { return None; } self.input[index..].chars().next() }
    fn advance_char(&mut self) -> Option<char> { let ch = self.peek_char()?; self.pos += ch.len_utf8(); Some(ch) }
    fn consume_single(&mut self) -> Span { let start = self.pos; self.advance_char(); Span::new(start, self.pos) }
}

fn is_identifier_start(ch: char) -> bool { ch == '_' || ch.is_ascii_alphabetic() }
fn is_identifier_continue(ch: char) -> bool { ch == '_' || ch.is_ascii_alphanumeric() }

fn keyword_from_str(text: &str) -> Option<Keyword> {
    use Keyword::*;
    match text {
        "if" => Some(If),
        "else" => Some(Else),
        "loop" => Some(Loop),
        "while" => Some(While),
        "each" => Some(Each),
        "in" => Some(In),
        "break" => Some(Break),
        "continue" => Some(Continue),
        "spill" => Some(Spill),
        "case" => Some(Case),
        "when" => Some(When),
        "spawn" => Some(Spawn),
        "await" => Some(Await),
        "stream" => Some(Stream),
        "guard" => Some(Guard),
        "async" => Some(Async),
        "detach" => Some(Detach),
        "cancel" => Some(Cancel),
        "let" => Some(Let),
        "mut" => Some(Mut),
        "borrow" => Some(Borrow),
        "tap" => Some(Tap),
        "dup" => Some(Dup),
        "return" => Some(Return),
        "oops" => Some(Oops),
        "say" => Some(Say),
        "match" => Some(Match),
        "type" => Some(Type),
        "trait" => Some(Trait),
        "pub" => Some(Pub),
        _ => None,
    }
}

