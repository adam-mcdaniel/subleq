use logos::{Logos, SpannedIter};

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
#[logos(skip r"[ \t\r]+")]
#[logos(skip(r"//[^\n]*", allow_greedy = true))]
pub enum Token<'a> {
    #[token("\n")] Newline,

    #[token("@")] At,
    #[token("#")] Hash,
    #[token("&")] Ampersand,
    #[token(":")] Colon,
    #[token(";")] Semicolon,
    #[token(",")] Comma,
    #[token(".")] Dot,
    #[token("=")] Equals,

    #[token("+")] Plus,
    #[token("-")] Minus,
    #[token("*")] Star,
    #[token("/")] Slash,
    #[token("%")] Percent,

    #[token("(")] LParen,
    #[token(")")] RParen,
    #[token("[")] LBracket,
    #[token("]")] RBracket,
    #[token("{")] LBrace,
    #[token("}")] RBrace,

    #[token("src")] Src,
    #[token("dst")] Dst,
    #[token("jmp")] Jmp,
    #[token("IO")] Io,
    #[token("HALT")] Halt,

    #[regex(r"-?[0-9]+")]
    Int(&'a str),
    #[regex(r#""(\\.|[^"])*""#)]
    Str(&'a str),
    #[regex(r#"'(\\.|[^'])'"#)]
    Chr(&'a str),
    #[regex(r"[a-zA-Z_][a-zA-Z0-9_]*")]
    Ident(&'a str),
}

/// Where the lexer met text that is not a token.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LexError {
    pub location: usize,
}

/// Feeds logos tokens to the parser in the `(start, token, end)` form it expects.
pub struct Lexer<'a> {
    tokens: SpannedIter<'a, Token<'a>>,
}

impl<'a> Lexer<'a> {
    pub fn new(code: &'a str) -> Self {
        Self { tokens: Token::lexer(code).spanned() }
    }
}

impl<'a> Iterator for Lexer<'a> {
    type Item = Result<(usize, Token<'a>, usize), LexError>;

    fn next(&mut self) -> Option<Self::Item> {
        let (token, span) = self.tokens.next()?;
        Some(match token {
            Ok(token) => Ok((span.start, token, span.end)),
            Err(()) => Err(LexError { location: span.start }),
        })
    }
}