use super::{Diagnostic, Span};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum TokenKind {
    Word(String),
    Number(String),
    Symbol(String),
    End,
}

#[derive(Clone, Debug)]
pub(super) struct Token {
    pub(super) kind: TokenKind,
    pub(super) span: Span,
}

pub(super) fn lex(source: &str) -> Result<Vec<Token>, Vec<Diagnostic>> {
    let trailing_spaces = source.len() - source.trim_end_matches(' ').len();
    let source = &source[..source.len() - trailing_spaces];
    let mut tokens = Vec::new();
    let mut line = 1;
    let mut column = 1;
    let mut characters = source.char_indices().peekable();

    while let Some((start, character)) = characters.next() {
        let span = Span { line, column };
        if character == '\n' {
            line += 1;
            column = 1;
            continue;
        }
        if character.is_whitespace() {
            column += 1;
            continue;
        }
        if character == '/' && characters.peek().is_some_and(|(_, next)| *next == '/') {
            characters.next();
            column += 2;
            while characters.peek().is_some_and(|(_, next)| *next != '\n') {
                characters.next();
                column += 1;
            }
            continue;
        }
        if character == '/' && characters.peek().is_some_and(|(_, next)| *next == '*') {
            characters.next();
            column += 2;
            let mut closed = false;
            while let Some((_, current)) = characters.next() {
                if current == '*' && characters.peek().is_some_and(|(_, next)| *next == '/') {
                    characters.next();
                    column += 2;
                    closed = true;
                    break;
                }
                if current == '\n' {
                    line += 1;
                    column = 1;
                } else {
                    column += 1;
                }
            }
            if !closed {
                return Err(vec![Diagnostic {
                    span,
                    message: "unterminated block comment".to_owned(),
                }]);
            }
            continue;
        }
        if character.is_alphabetic() || character == '_' || character == '$' {
            let mut end = start + character.len_utf8();
            column += 1;
            while characters
                .peek()
                .is_some_and(|(_, next)| next.is_alphanumeric() || *next == '_' || *next == '$')
            {
                let (next_start, next) = characters.next().expect("peeked character exists");
                end = next_start + next.len_utf8();
                column += 1;
            }
            tokens.push(Token {
                kind: TokenKind::Word(source[start..end].to_owned()),
                span,
            });
            continue;
        }
        if character.is_ascii_digit()
            || (character == '.'
                && characters
                    .peek()
                    .is_some_and(|(_, next)| next.is_ascii_digit()))
        {
            let mut end = start + character.len_utf8();
            column += 1;
            while characters
                .peek()
                .is_some_and(|(_, next)| next.is_ascii_digit())
            {
                let (next_start, next) = characters.next().expect("peeked digit exists");
                end = next_start + next.len_utf8();
                column += 1;
            }
            if character != '.' && characters.peek().is_some_and(|(_, next)| *next == '.') {
                let (dot_start, dot) = characters.next().expect("peeked decimal point exists");
                end = dot_start + dot.len_utf8();
                column += 1;
                while characters
                    .peek()
                    .is_some_and(|(_, next)| next.is_ascii_digit())
                {
                    let (next_start, next) = characters.next().expect("peeked digit exists");
                    end = next_start + next.len_utf8();
                    column += 1;
                }
            }
            if characters
                .peek()
                .is_some_and(|(_, next)| matches!(next, 'e' | 'E'))
            {
                let (exponent_start, exponent) = characters.next().expect("peeked exponent exists");
                end = exponent_start + exponent.len_utf8();
                column += 1;
                if characters
                    .peek()
                    .is_some_and(|(_, next)| matches!(next, '+' | '-'))
                {
                    let (sign_start, sign) = characters.next().expect("peeked sign exists");
                    end = sign_start + sign.len_utf8();
                    column += 1;
                }
                if !characters
                    .peek()
                    .is_some_and(|(_, next)| next.is_ascii_digit())
                {
                    return Err(vec![Diagnostic {
                        span,
                        message: "expected digits in real exponent".to_owned(),
                    }]);
                }
                while characters
                    .peek()
                    .is_some_and(|(_, next)| next.is_ascii_digit())
                {
                    let (next_start, next) = characters.next().expect("peeked digit exists");
                    end = next_start + next.len_utf8();
                    column += 1;
                }
            }
            tokens.push(Token {
                kind: TokenKind::Number(source[start..end].to_owned()),
                span,
            });
            continue;
        }

        let is_two_character_symbol = characters.peek().is_some_and(|(_, next)| {
            matches!(
                (character, *next),
                ('+', '+')
                    | ('-', '-')
                    | ('+', '=')
                    | ('-', '=')
                    | ('*', '=')
                    | ('/', '=')
                    | ('=', '=')
                    | ('!', '=')
                    | ('<', '=')
                    | ('>', '=')
                    | ('&', '&')
                    | ('|', '|')
            )
        });
        if is_two_character_symbol {
            let (next_start, next) = characters.next().expect("peeked symbol exists");
            let end = next_start + next.len_utf8();
            tokens.push(Token {
                kind: TokenKind::Symbol(source[start..end].to_owned()),
                span,
            });
            column += 2;
            continue;
        }
        if "{}();,.=+-*/%!<>".contains(character) {
            tokens.push(Token {
                kind: TokenKind::Symbol(character.to_string()),
                span,
            });
            column += 1;
            continue;
        }
        return Err(vec![Diagnostic {
            span,
            message: format!("unexpected character {character:?}"),
        }]);
    }

    column += trailing_spaces;
    tokens.push(Token {
        kind: TokenKind::End,
        span: Span { line, column },
    });
    Ok(tokens)
}
