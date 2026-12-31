use super::lexer::{Token, TokenKind, lex};
use super::*;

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
            TokenKind::Word(name)
                if !matches!(
                    name.as_str(),
                    "abstract"
                        | "assert"
                        | "boolean"
                        | "break"
                        | "byte"
                        | "case"
                        | "catch"
                        | "char"
                        | "class"
                        | "const"
                        | "continue"
                        | "default"
                        | "do"
                        | "double"
                        | "else"
                        | "enum"
                        | "extends"
                        | "final"
                        | "finally"
                        | "float"
                        | "for"
                        | "goto"
                        | "if"
                        | "implements"
                        | "import"
                        | "instanceof"
                        | "int"
                        | "interface"
                        | "long"
                        | "native"
                        | "new"
                        | "package"
                        | "private"
                        | "protected"
                        | "public"
                        | "return"
                        | "short"
                        | "static"
                        | "strictfp"
                        | "super"
                        | "switch"
                        | "synchronized"
                        | "this"
                        | "throw"
                        | "throws"
                        | "transient"
                        | "try"
                        | "void"
                        | "volatile"
                        | "while"
                        | "true"
                        | "false"
                        | "null"
                ) =>
            {
                Ok((name, token.span))
            }
            _ => Err(vec![Diagnostic {
                span: token.span,
                message: "expected an identifier".to_owned(),
            }]),
        }
    }

    fn directive(&mut self, import: bool) -> Result<(), Vec<Diagnostic>> {
        self.advance();
        let static_import = import && self.word_is("static");
        if static_import {
            self.advance();
        }
        self.take_identifier()?;
        let mut segments = 1;
        while self.symbol_is(".") {
            self.advance();
            if import && self.symbol_is("*") {
                self.advance();
                break;
            }
            self.take_identifier()?;
            segments += 1;
        }
        if static_import && segments < 2 {
            return self.diagnostic("a static import needs a qualified name");
        }
        self.take_symbol(";")?;
        Ok(())
    }

    fn modifiers(&mut self) -> Result<(bool, bool), Vec<Diagnostic>> {
        let mut seen = std::collections::HashSet::new();
        let mut visibility = false;
        let mut public = false;
        let mut is_static = false;
        while self.is_modifier() {
            let token = self.advance();
            let TokenKind::Word(modifier) = token.kind else {
                unreachable!()
            };
            if !seen.insert(modifier.clone())
                || (matches!(modifier.as_str(), "public" | "private" | "protected") && visibility)
            {
                return Err(vec![Diagnostic {
                    span: token.span,
                    message: "duplicate or conflicting modifiers".to_owned(),
                }]);
            }
            visibility |= matches!(modifier.as_str(), "public" | "private" | "protected");
            public |= modifier == "public";
            is_static |= modifier == "static";
        }
        Ok((public, is_static))
    }

    fn program(&mut self) -> Result<Program, Vec<Diagnostic>> {
        if self.word_is("package") {
            self.directive(false)?;
        }
        while self.word_is("import") {
            self.directive(true)?;
        }
        let class_modifiers = self.index;
        self.modifiers()?;
        if self.tokens[class_modifiers..self.index].iter().any(|token|
            matches!(&token.kind, TokenKind::Word(name) if name != "public" && name != "final")) {
            return self.diagnostic("invalid top-level class modifier");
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
            if is_builtin(&method.name)
                && (super_karel || !matches!(method.name.as_str(), "turnRight" | "turnAround"))
            {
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
            validated: Default::default(),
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
        let (public, is_static) = self.modifiers()?;
        let result = self.parse_type(true)?;
        let (name, span) = self.take_identifier()?;
        if name == "run" && is_static {
            return Err(vec![Diagnostic {
                span,
                message: "run must be an instance method".to_owned(),
            }]);
        }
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
            is_static,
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
        if self.depth >= 64 {
            return self.diagnostic("statement nesting exceeds the 64-level parser limit");
        }
        self.depth += 1;
        let result = self.statement_inner();
        self.depth -= 1;
        result
    }

    fn statement_inner(&mut self) -> Result<Statement, Vec<Diagnostic>> {
        if self.symbol_is("{") {
            return self.block_statement();
        }
        if self.word_is("if") {
            return self.if_statement();
        }
        if self.word_is("while") {
            return self.while_statement();
        }
        if self.word_is("for") {
            return self.for_statement();
        }
        if self.word_is("return") {
            return self.return_statement();
        }
        if self.symbol_is(";") {
            return Ok(Statement::Empty(self.advance().span));
        }
        if self.is_variable_type() {
            return self.variable_statement(true);
        }
        self.simple_statement(true)
    }

    fn block_statement(&mut self) -> Result<Statement, Vec<Diagnostic>> {
        let span = self.advance().span;
        let mut statements = Vec::new();
        while !self.symbol_is("}") {
            if matches!(self.current().kind, TokenKind::End) {
                return self.diagnostic("expected `}` to close the block");
            }
            statements.push(self.statement()?);
        }
        self.advance();
        Ok(Statement::Block(statements, span))
    }

    fn if_statement(&mut self) -> Result<Statement, Vec<Diagnostic>> {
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
        Ok(Statement::If {
            condition,
            yes,
            no,
            span,
        })
    }

    fn while_statement(&mut self) -> Result<Statement, Vec<Diagnostic>> {
        let span = self.advance().span;
        self.take_symbol("(")?;
        let condition = self.expression(0)?;
        self.take_symbol(")")?;
        Ok(Statement::While {
            condition,
            body: Box::new(self.statement()?),
            span,
        })
    }

    fn return_statement(&mut self) -> Result<Statement, Vec<Diagnostic>> {
        let span = self.advance().span;
        let value = if self.symbol_is(";") {
            None
        } else {
            Some(self.expression(0)?)
        };
        self.take_symbol(";")?;
        Ok(Statement::Return(value, span))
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
            let span = self.current().span;
            let next = self.tokens.get(self.index + 1).map(|token| &token.kind);
            if let Some(TokenKind::Symbol(operator)) = next
                && ["=", "+=", "-=", "*=", "/=", "++", "--"].contains(&operator.as_str())
            {
                let name = name.clone();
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
        let span = expression.span();
        Ok(Statement::Expression(expression, span))
    }

    fn expression(&mut self, minimum_precedence: u8) -> Result<Expression, Vec<Diagnostic>> {
        if self.depth >= 64 {
            return self.diagnostic("expression nesting exceeds the 64-level parser limit");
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
            if self.symbol_is("+") || self.symbol_is("-") {
                return self.diagnostic(
                    "parenthesize a signed operand after a binary operator, for example 3 + (-2)",
                );
            }
            let right = self.expression(precedence + 1)?;
            left = Expression::Binary {
                operator,
                left: Box::new(left),
                right: Box::new(right),
                span,
            };
            self.check_expression_depth(&left)?;
        }
        Ok(left)
    }

    fn check_expression_depth(&self, expression: &Expression) -> Result<(), Vec<Diagnostic>> {
        let mut pending = vec![(expression, 1usize)];
        while let Some((expression, depth)) = pending.pop() {
            if depth > 64 {
                return Err(vec![Diagnostic {
                    span: expression.span(),
                    message: "expression tree exceeds the 64-level limit".to_owned(),
                }]);
            }
            match expression {
                Expression::Unary { value, .. } => pending.push((value, depth + 1)),
                Expression::Binary { left, right, .. } => {
                    pending.push((left, depth + 1));
                    pending.push((right, depth + 1));
                }
                Expression::Call(_, arguments, _) => {
                    pending.extend(arguments.iter().map(|argument| (argument, depth + 1)))
                }
                _ => {}
            }
        }
        Ok(())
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
            TokenKind::Number(number) if number.contains(['.', 'e', 'E']) => number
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
            TokenKind::Number(number) => (if number.len() > 1 && number.starts_with('0') {
                i32::from_str_radix(&number, 8)
            } else {
                number.parse::<i32>()
            })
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
