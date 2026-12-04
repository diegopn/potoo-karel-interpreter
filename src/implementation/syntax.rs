#[derive(Clone, Debug)]
pub struct Program {
    super_karel: bool,
    methods: HashMap<String, Arc<Method>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Type {
    Void,
    Integer,
    Real,
    Boolean,
    Color,
}

#[derive(Clone, Debug)]
struct Parameter {
    name: String,
    ty: Type,
    span: Span,
}

#[derive(Clone, Debug)]
struct Method {
    name: String,
    public: bool,
    result: Type,
    parameters: Vec<Parameter>,
    body: Statement,
    span: Span,
}

#[derive(Clone, Debug)]
enum Statement {
    Block(Vec<Statement>, Span),
    Variable {
        name: String,
        ty: Type,
        initializer: Option<Expression>,
        span: Span,
    },
    Assign {
        name: String,
        operator: String,
        value: Expression,
        span: Span,
    },
    Expression(Expression, Span),
    If {
        condition: Expression,
        yes: Box<Statement>,
        no: Option<Box<Statement>>,
        span: Span,
    },
    While {
        condition: Expression,
        body: Box<Statement>,
        span: Span,
    },
    For {
        initializer: Option<Box<Statement>>,
        condition: Option<Expression>,
        update: Option<Box<Statement>>,
        body: Box<Statement>,
        span: Span,
    },
    Return(Option<Expression>, Span),
    Empty(Span),
}

#[derive(Clone, Debug)]
enum Expression {
    Integer(i64, Span),
    Real(f64, Span),
    Boolean(bool, Span),
    Color(Color, Span),
    Name(String, Span),
    Call(String, Vec<Expression>, Span),
    Unary {
        operator: String,
        value: Box<Expression>,
        span: Span,
    },
    Binary {
        operator: String,
        left: Box<Expression>,
        right: Box<Expression>,
        span: Span,
    },
}

impl Expression {
    fn span(&self) -> Span {
        match self {
            Self::Integer(_, span)
            | Self::Real(_, span)
            | Self::Boolean(_, span)
            | Self::Color(_, span)
            | Self::Name(_, span)
            | Self::Call(_, _, span) => *span,
            Self::Unary { span, .. } | Self::Binary { span, .. } => *span,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum TokenKind {
    Word(String),
    Number(String),
    Symbol(String),
    End,
}

#[derive(Clone, Debug)]
struct Token {
    kind: TokenKind,
    span: Span,
}

fn lex(source: &str) -> Result<Vec<Token>, Vec<Diagnostic>> {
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
        if character.is_ascii_digit() {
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
            if characters.peek().is_some_and(|(_, next)| *next == '.')
                && characters
                    .clone()
                    .nth(1)
                    .is_some_and(|(_, next)| next.is_ascii_digit())
            {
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

struct Parser {
    tokens: Vec<Token>,
    index: usize,
    depth: usize,
}

impl Parser {
    fn new(tokens: Vec<Token>) -> Self {
        Self {
            tokens,
            index: 0,
            depth: 0,
        }
    }

    fn current(&self) -> &Token {
        &self.tokens[self.index]
    }

    fn advance(&mut self) -> Token {
        let token = self.current().clone();
        if !matches!(token.kind, TokenKind::End) {
            self.index += 1;
        }
        token
    }

    fn word_is(&self, word: &str) -> bool {
        matches!(&self.current().kind, TokenKind::Word(value) if value == word)
    }

    fn symbol_is(&self, symbol: &str) -> bool {
        matches!(&self.current().kind, TokenKind::Symbol(value) if value == symbol)
    }

    fn diagnostic<T>(&self, message: impl Into<String>) -> Result<T, Vec<Diagnostic>> {
        Err(vec![Diagnostic {
            span: self.current().span,
            message: message.into(),
        }])
    }

    fn take_word(&mut self, word: &str) -> Result<Token, Vec<Diagnostic>> {
        if self.word_is(word) {
            Ok(self.advance())
        } else {
            self.diagnostic(format!("expected `{word}`"))
        }
    }

    fn take_symbol(&mut self, symbol: &str) -> Result<Token, Vec<Diagnostic>> {
        if self.symbol_is(symbol) {
            Ok(self.advance())
        } else {
            self.diagnostic(format!("expected `{symbol}`"))
        }
    }

    fn take_identifier(&mut self) -> Result<(String, Span), Vec<Diagnostic>> {
        let token = self.advance();
        match token.kind {
            TokenKind::Word(name) => Ok((name, token.span)),
            _ => Err(vec![Diagnostic {
                span: token.span,
                message: "expected an identifier".to_owned(),
            }]),
        }
    }

    fn skip_to_semicolon(&mut self) -> Result<(), Vec<Diagnostic>> {
        while !self.symbol_is(";") {
            if matches!(self.current().kind, TokenKind::End) {
                return self.diagnostic("expected `;` before end of source");
            }
            self.advance();
        }
        self.advance();
        Ok(())
    }

    fn program(&mut self) -> Result<Program, Vec<Diagnostic>> {
        while self.word_is("package") || self.word_is("import") {
            self.skip_to_semicolon()?;
        }
        while self.is_modifier() {
            self.advance();
        }
        self.take_word("class")?;
        self.take_identifier()?;
        self.take_word("extends")?;
        let (base, base_span) = self.take_identifier()?;
        let super_karel = match base.as_str() {
            "Karel" => false,
            "SuperKarel" => true,
            _ => {
                return Err(vec![Diagnostic {
                    span: base_span,
                    message: "a Karel Robot class must extend Karel or SuperKarel".to_owned(),
                }]);
            }
        };
        self.take_symbol("{")?;
        let mut methods = HashMap::new();
        while !self.symbol_is("}") {
            if matches!(self.current().kind, TokenKind::End) {
                return self.diagnostic("expected `}` to close the class");
            }
            let method = self.method()?;
            if is_builtin(&method.name) {
                return Err(vec![Diagnostic {
                    span: method.span,
                    message: format!("{} is reserved by the Karel runtime", method.name),
                }]);
            }
            if methods.contains_key(&method.name) {
                return Err(vec![Diagnostic {
                    span: method.span,
                    message: format!("duplicate method {}", method.name),
                }]);
            }
            methods.insert(method.name.clone(), Arc::new(method));
        }
        self.advance();
        if !matches!(self.current().kind, TokenKind::End) {
            return self.diagnostic("unexpected content after the class definition");
        }
        match methods.get("run") {
            Some(method)
                if method.public && method.result == Type::Void && method.parameters.is_empty() => {
            }
            Some(method) => {
                return Err(vec![Diagnostic {
                    span: method.span,
                    message: "the entry method must be `public void run()` with no parameters"
                        .to_owned(),
                }]);
            }
            None => {
                return self.diagnostic("class must define `public void run()`");
            }
        }
        Ok(Program {
            super_karel,
            methods,
        })
    }

    fn is_modifier(&self) -> bool {
        [
            "public",
            "private",
            "protected",
            "static",
            "final",
            "synchronized",
        ]
        .iter()
        .any(|modifier| self.word_is(modifier))
    }

    fn method(&mut self) -> Result<Method, Vec<Diagnostic>> {
        let mut public = false;
        while self.is_modifier() {
            public |= self.word_is("public");
            self.advance();
        }
        let result = self.parse_type(true)?;
        let (name, span) = self.take_identifier()?;
        self.take_symbol("(")?;
        let mut parameters = Vec::new();
        if !self.symbol_is(")") {
            loop {
                let ty = self.parse_type(false)?;
                let (parameter, parameter_span) = self.take_identifier()?;
                parameters.push(Parameter {
                    name: parameter,
                    ty,
                    span: parameter_span,
                });
                if !self.symbol_is(",") {
                    break;
                }
                self.advance();
            }
        }
        self.take_symbol(")")?;
        let body = self.statement()?;
        if !matches!(body, Statement::Block(_, _)) {
            return Err(vec![Diagnostic {
                span,
                message: "method body must be a block".to_owned(),
            }]);
        }
        Ok(Method {
            name,
            public,
            result,
            parameters,
            body,
            span,
        })
    }

    fn parse_type(&mut self, allow_void: bool) -> Result<Type, Vec<Diagnostic>> {
        let token = self.advance();
        match token.kind {
            TokenKind::Word(name) if allow_void && name == "void" => Ok(Type::Void),
            TokenKind::Word(name) if name == "int" => Ok(Type::Integer),
            TokenKind::Word(name) if name == "double" => Ok(Type::Real),
            TokenKind::Word(name) if name == "boolean" => Ok(Type::Boolean),
            TokenKind::Word(name) if name == "Color" => Ok(Type::Color),
            _ => Err(vec![Diagnostic {
                span: token.span,
                message: "expected `void`, `int`, `double`, `boolean`, or `Color`".to_owned(),
            }]),
        }
    }

    fn statement(&mut self) -> Result<Statement, Vec<Diagnostic>> {
        if self.depth >= 256 {
            return self.diagnostic("statement nesting exceeds the 256-level parser limit");
        }
        self.depth += 1;
        let result = self.statement_inner();
        self.depth -= 1;
        result
    }

    fn statement_inner(&mut self) -> Result<Statement, Vec<Diagnostic>> {
        if self.symbol_is("{") {
            let span = self.advance().span;
            let mut statements = Vec::new();
            while !self.symbol_is("}") {
                if matches!(self.current().kind, TokenKind::End) {
                    return self.diagnostic("expected `}` to close the block");
                }
                statements.push(self.statement()?);
            }
            self.advance();
            return Ok(Statement::Block(statements, span));
        }
        if self.word_is("if") {
            let span = self.advance().span;
            self.take_symbol("(")?;
            let condition = self.expression(0)?;
            self.take_symbol(")")?;
            let yes = Box::new(self.statement()?);
            let no = if self.word_is("else") {
                self.advance();
                Some(Box::new(self.statement()?))
            } else {
                None
            };
            return Ok(Statement::If {
                condition,
                yes,
                no,
                span,
            });
        }
        if self.word_is("while") {
            let span = self.advance().span;
            self.take_symbol("(")?;
            let condition = self.expression(0)?;
            self.take_symbol(")")?;
            return Ok(Statement::While {
                condition,
                body: Box::new(self.statement()?),
                span,
            });
        }
        if self.word_is("for") {
            return self.for_statement();
        }
        if self.word_is("return") {
            let span = self.advance().span;
            let value = if self.symbol_is(";") {
                None
            } else {
                Some(self.expression(0)?)
            };
            self.take_symbol(";")?;
            return Ok(Statement::Return(value, span));
        }
        if self.symbol_is(";") {
            return Ok(Statement::Empty(self.advance().span));
        }
        if self.is_variable_type() {
            return self.variable_statement(true);
        }
        self.simple_statement(true)
    }

    fn is_variable_type(&self) -> bool {
        ["int", "double", "boolean", "Color"]
            .iter()
            .any(|word| self.word_is(word))
    }

    fn variable_statement(&mut self, semicolon: bool) -> Result<Statement, Vec<Diagnostic>> {
        let ty = self.parse_type(false)?;
        let (name, span) = self.take_identifier()?;
        let initializer = if self.symbol_is("=") {
            self.advance();
            Some(self.expression(0)?)
        } else {
            None
        };
        if semicolon {
            self.take_symbol(";")?;
        }
        Ok(Statement::Variable {
            name,
            ty,
            initializer,
            span,
        })
    }

    fn for_statement(&mut self) -> Result<Statement, Vec<Diagnostic>> {
        let span = self.advance().span;
        self.take_symbol("(")?;
        let initializer = if self.symbol_is(";") {
            None
        } else if self.is_variable_type() {
            Some(Box::new(self.variable_statement(false)?))
        } else {
            Some(Box::new(self.simple_statement(false)?))
        };
        self.take_symbol(";")?;
        let condition = if self.symbol_is(";") {
            None
        } else {
            Some(self.expression(0)?)
        };
        self.take_symbol(";")?;
        let update = if self.symbol_is(")") {
            None
        } else {
            Some(Box::new(self.simple_statement(false)?))
        };
        self.take_symbol(")")?;
        let body = Box::new(self.statement()?);
        Ok(Statement::For {
            initializer,
            condition,
            update,
            body,
            span,
        })
    }

    fn simple_statement(&mut self, semicolon: bool) -> Result<Statement, Vec<Diagnostic>> {
        if self.symbol_is("++") || self.symbol_is("--") {
            let operator = self.advance();
            let (name, _) = self.take_identifier()?;
            if semicolon {
                self.take_symbol(";")?;
            }
            return Ok(Statement::Assign {
                name,
                operator: match operator.kind {
                    TokenKind::Symbol(value) => value,
                    _ => unreachable!(),
                },
                value: Expression::Integer(1, operator.span),
                span: operator.span,
            });
        }
        if let TokenKind::Word(name) = &self.current().kind {
            let name = name.clone();
            let span = self.current().span;
            let next = self.tokens.get(self.index + 1).map(|token| &token.kind);
            if let Some(TokenKind::Symbol(operator)) = next
                && ["=", "+=", "-=", "*=", "/=", "++", "--"].contains(&operator.as_str())
            {
                self.advance();
                let operator = match self.advance().kind {
                    TokenKind::Symbol(value) => value,
                    _ => unreachable!(),
                };
                let value = if operator == "++" || operator == "--" {
                    Expression::Integer(1, span)
                } else {
                    self.expression(0)?
                };
                if semicolon {
                    self.take_symbol(";")?;
                }
                return Ok(Statement::Assign {
                    name,
                    operator,
                    value,
                    span,
                });
            }
        }
        let expression = self.expression(0)?;
        if semicolon {
            self.take_symbol(";")?;
        }
        Ok(Statement::Expression(expression.clone(), expression.span()))
    }

    fn expression(&mut self, minimum_precedence: u8) -> Result<Expression, Vec<Diagnostic>> {
        if self.depth >= 256 {
            return self.diagnostic("expression nesting exceeds the 256-level parser limit");
        }
        self.depth += 1;
        let result = self.expression_inner(minimum_precedence);
        self.depth -= 1;
        result
    }

    fn expression_inner(&mut self, minimum_precedence: u8) -> Result<Expression, Vec<Diagnostic>> {
        let mut left = self.prefix()?;
        loop {
            let Some((operator, precedence)) = self.binary_operator() else {
                break;
            };
            if precedence < minimum_precedence {
                break;
            }
            let span = left.span();
            self.advance();
            let right = self.expression(precedence + 1)?;
            left = Expression::Binary {
                operator,
                left: Box::new(left),
                right: Box::new(right),
                span,
            };
        }
        Ok(left)
    }

    fn binary_operator(&self) -> Option<(String, u8)> {
        let TokenKind::Symbol(operator) = &self.current().kind else {
            return None;
        };
        let precedence = match operator.as_str() {
            "||" => 1,
            "&&" => 2,
            "==" | "!=" => 3,
            "<" | "<=" | ">" | ">=" => 4,
            "+" | "-" => 5,
            "*" | "/" | "%" => 6,
            _ => return None,
        };
        Some((operator.clone(), precedence))
    }

    fn prefix(&mut self) -> Result<Expression, Vec<Diagnostic>> {
        if self.symbol_is("-")
            && matches!(
                self.tokens.get(self.index + 1).map(|token| &token.kind),
                Some(TokenKind::Number(number)) if number == "2147483648"
            )
        {
            let span = self.advance().span;
            self.advance();
            return Ok(Expression::Integer(i64::from(i32::MIN), span));
        }
        let token = self.advance();
        match token.kind {
            TokenKind::Number(number) if number.contains('.') => number
                .parse::<f64>()
                .ok()
                .filter(|value| value.is_finite())
                .map(|value| Expression::Real(value, token.span))
                .ok_or_else(|| {
                    vec![Diagnostic {
                        span: token.span,
                        message: "real literal is out of range".to_owned(),
                    }]
                }),
            TokenKind::Number(number) => number
                .parse::<i32>()
                .map(|value| Expression::Integer(i64::from(value), token.span))
                .map_err(|_| {
                    vec![Diagnostic {
                        span: token.span,
                        message: "integer literal is out of range".to_owned(),
                    }]
                }),
            TokenKind::Word(word) if word == "true" => Ok(Expression::Boolean(true, token.span)),
            TokenKind::Word(word) if word == "false" => Ok(Expression::Boolean(false, token.span)),
            TokenKind::Word(word) if word == "null" => {
                Ok(Expression::Color(Color::NoColor, token.span))
            }
            TokenKind::Symbol(operator)
                if operator == "!" || operator == "-" || operator == "+" =>
            {
                let value = self.expression(7)?;
                Ok(Expression::Unary {
                    operator,
                    value: Box::new(value),
                    span: token.span,
                })
            }
            TokenKind::Symbol(open) if open == "(" => {
                let expression = self.expression(0)?;
                self.take_symbol(")")?;
                Ok(expression)
            }
            TokenKind::Word(name) => {
                if name == "Color" && self.symbol_is(".") {
                    self.advance();
                    let (color, color_span) = self.take_identifier()?;
                    return Color::from_name(&color)
                        .map(|color| Expression::Color(color, color_span))
                        .ok_or_else(|| {
                            vec![Diagnostic {
                                span: color_span,
                                message: format!("unknown color {color}"),
                            }]
                        });
                }
                if let Some(color) = Color::from_name(&name) {
                    return Ok(Expression::Color(color, token.span));
                }
                if self.symbol_is("(") {
                    self.advance();
                    let mut arguments = Vec::new();
                    if !self.symbol_is(")") {
                        arguments.push(self.expression(0)?);
                        while self.symbol_is(",") {
                            self.advance();
                            arguments.push(self.expression(0)?);
                        }
                    }
                    self.take_symbol(")")?;
                    return Ok(Expression::Call(name, arguments, token.span));
                }
                Ok(Expression::Name(name, token.span))
            }
            _ => Err(vec![Diagnostic {
                span: token.span,
                message: "expected a Karel expression".to_owned(),
            }]),
        }
    }
}

pub fn parse(source: &str) -> Result<Program, Vec<Diagnostic>> {
    Parser::new(lex(source)?).program()
}
