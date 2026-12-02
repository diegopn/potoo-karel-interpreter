#![forbid(unsafe_code)]

use std::{
    collections::{HashMap, HashSet},
    fmt,
    sync::Arc,
};

const NONZERO_RANDOM_SEED: u64 = 0x9e37_79b9_7f4a_7c15;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Span {
    pub line: usize,
    pub column: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnostic {
    pub span: Span,
    pub message: String,
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{}:{}: {}",
            self.span.line, self.span.column, self.message
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Position {
    pub x: u32,
    pub y: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Direction {
    North,
    East,
    South,
    West,
}

impl Direction {
    pub fn left(self) -> Self {
        match self {
            Self::North => Self::West,
            Self::West => Self::South,
            Self::South => Self::East,
            Self::East => Self::North,
        }
    }

    pub fn right(self) -> Self {
        match self {
            Self::North => Self::East,
            Self::East => Self::South,
            Self::South => Self::West,
            Self::West => Self::North,
        }
    }

    pub fn opposite(self) -> Self {
        match self {
            Self::North => Self::South,
            Self::East => Self::West,
            Self::South => Self::North,
            Self::West => Self::East,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Color {
    Red,
    Orange,
    Yellow,
    Green,
    Blue,
    Magenta,
    Cyan,
    Black,
    White,
    Gray,
    Brown,
    Pink,
    LightGray,
    DarkGray,
    NoColor,
}

impl Color {
    pub fn from_name(name: &str) -> Option<Self> {
        match name.to_ascii_uppercase().as_str() {
            "RED" => Some(Self::Red),
            "ORANGE" => Some(Self::Orange),
            "YELLOW" => Some(Self::Yellow),
            "GREEN" => Some(Self::Green),
            "BLUE" => Some(Self::Blue),
            "MAGENTA" => Some(Self::Magenta),
            "CYAN" => Some(Self::Cyan),
            "BLACK" => Some(Self::Black),
            "WHITE" => Some(Self::White),
            "GRAY" | "GREY" => Some(Self::Gray),
            "BROWN" => Some(Self::Brown),
            "PINK" => Some(Self::Pink),
            "LIGHT_GRAY" | "LIGHTGRAY" => Some(Self::LightGray),
            "DARK_GRAY" | "DARKGRAY" => Some(Self::DarkGray),
            "NO_COLOR" | "NOCOLOR" => Some(Self::NoColor),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorldError {
    pub message: String,
}

impl fmt::Display for WorldError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for WorldError {}

/// A finite, one-based grid that supplies the environment for a Karel program.
pub struct World {
    width: u32,
    height: u32,
    robot: Position,
    direction: Direction,
    beeper_bag: Option<u64>,
    beepers: HashMap<Position, u64>,
    walls: HashSet<(Position, Direction)>,
    colors: HashMap<Position, Color>,
    random_state: u64,
}

impl World {
    pub fn new(width: u32, height: u32) -> Result<Self, WorldError> {
        if width == 0 || height == 0 {
            return Err(WorldError {
                message: "world width and height must be positive".to_owned(),
            });
        }
        if u64::from(width) * u64::from(height) > 1_000_000 {
            return Err(WorldError {
                message: "world exceeds the one-million-corner limit".to_owned(),
            });
        }
        let random_state = system_random_seed()?;
        Ok(Self {
            width,
            height,
            robot: Position { x: 1, y: 1 },
            direction: Direction::East,
            beeper_bag: None,
            beepers: HashMap::new(),
            walls: HashSet::new(),
            colors: HashMap::new(),
            random_state,
        })
    }

    /// Creates a standard 10 by 10 world seeded from the operating system.
    ///
    /// Panics if the operating system cannot provide random data. Use
    /// [`World::try_standard`] when that failure must be handled.
    pub fn standard() -> Self {
        Self::try_standard().expect("operating system random source is unavailable")
    }

    /// Creates a standard world and returns an error if random initialization fails.
    pub fn try_standard() -> Result<Self, WorldError> {
        Self::new(10, 10)
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    pub fn robot_position(&self) -> Position {
        self.robot
    }

    pub fn direction(&self) -> Direction {
        self.direction
    }

    /// `None` represents the unbounded beeper bag used by the Stanford reader.
    pub fn beepers_in_bag(&self) -> Option<u64> {
        self.beeper_bag
    }

    pub fn beepers_at(&self, position: Position) -> u64 {
        self.beepers.get(&position).copied().unwrap_or(0)
    }

    pub fn color_at(&self, position: Position) -> Option<Color> {
        self.colors.get(&position).copied()
    }

    pub fn beeper_piles(&self) -> Vec<(Position, u64)> {
        self.beepers
            .iter()
            .map(|(position, count)| (*position, *count))
            .collect()
    }

    pub fn colored_corners(&self) -> Vec<(Position, Color)> {
        self.colors
            .iter()
            .map(|(position, color)| (*position, *color))
            .collect()
    }

    pub fn set_random_seed(&mut self, seed: u64) {
        self.random_state = if seed == 0 { NONZERO_RANDOM_SEED } else { seed };
    }

    pub fn set_robot(
        &mut self,
        position: Position,
        direction: Direction,
    ) -> Result<(), WorldError> {
        self.ensure_position(position)?;
        self.robot = position;
        self.direction = direction;
        Ok(())
    }

    pub fn set_beeper_bag(&mut self, count: Option<u64>) {
        self.beeper_bag = count;
    }

    pub fn set_beepers(&mut self, position: Position, count: u64) -> Result<(), WorldError> {
        self.ensure_position(position)?;
        if count == 0 {
            self.beepers.remove(&position);
        } else {
            self.beepers.insert(position, count);
        }
        Ok(())
    }

    pub fn add_wall(&mut self, position: Position, direction: Direction) -> Result<(), WorldError> {
        self.ensure_position(position)?;
        self.walls.insert((position, direction));
        if let Some(neighbor) = Self::neighbor(position, direction)
            && self.contains(neighbor)
        {
            self.walls.insert((neighbor, direction.opposite()));
        }
        Ok(())
    }

    pub fn set_corner_color(
        &mut self,
        position: Position,
        color: Option<Color>,
    ) -> Result<(), WorldError> {
        self.ensure_position(position)?;
        if let Some(color) = color.filter(|color| *color != Color::NoColor) {
            self.colors.insert(position, color);
        } else {
            self.colors.remove(&position);
        }
        Ok(())
    }

    pub fn front_is_clear(&self) -> bool {
        self.is_clear_from(self.robot, self.direction)
    }

    pub fn left_is_clear(&self) -> bool {
        self.is_clear_from(self.robot, self.direction.left())
    }

    pub fn right_is_clear(&self) -> bool {
        self.is_clear_from(self.robot, self.direction.right())
    }

    pub fn has_wall(&self, position: Position, direction: Direction) -> bool {
        !self.is_clear_from(position, direction)
    }

    fn contains(&self, position: Position) -> bool {
        position.x >= 1 && position.x <= self.width && position.y >= 1 && position.y <= self.height
    }

    fn ensure_position(&self, position: Position) -> Result<(), WorldError> {
        if self.contains(position) {
            Ok(())
        } else {
            Err(WorldError {
                message: format!(
                    "corner ({}, {}) is outside the {} by {} world",
                    position.x, position.y, self.width, self.height
                ),
            })
        }
    }

    fn neighbor(position: Position, direction: Direction) -> Option<Position> {
        match direction {
            Direction::North => Some(Position {
                x: position.x,
                y: position.y.checked_add(1)?,
            }),
            Direction::East => Some(Position {
                x: position.x.checked_add(1)?,
                y: position.y,
            }),
            Direction::South => Some(Position {
                x: position.x,
                y: position.y.checked_sub(1)?,
            }),
            Direction::West => Some(Position {
                x: position.x.checked_sub(1)?,
                y: position.y,
            }),
        }
    }

    fn is_clear_from(&self, position: Position, direction: Direction) -> bool {
        let Some(neighbor) = Self::neighbor(position, direction) else {
            return false;
        };
        self.contains(neighbor) && !self.walls.contains(&(position, direction))
    }

    fn random(&mut self, probability: f64) -> bool {
        self.random_state ^= self.random_state << 13;
        self.random_state ^= self.random_state >> 7;
        self.random_state ^= self.random_state << 17;
        let sample = (self.random_state >> 11) as f64 / ((1u64 << 53) as f64);
        sample < probability
    }
}

fn system_random_seed() -> Result<u64, WorldError> {
    let mut bytes = [0; std::mem::size_of::<u64>()];
    getrandom::fill(&mut bytes).map_err(|error| WorldError {
        message: format!("could not initialize the random source: {error}"),
    })?;
    let seed = u64::from_ne_bytes(bytes);
    Ok(if seed == 0 { NONZERO_RANDOM_SEED } else { seed })
}

impl Default for World {
    fn default() -> Self {
        Self::standard()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WorldEvent {
    Moved {
        from: Position,
        to: Position,
    },
    Turned {
        direction: Direction,
    },
    PutBeeper {
        position: Position,
    },
    PickedBeeper {
        position: Position,
    },
    Painted {
        position: Position,
        color: Option<Color>,
    },
}

/// The embedding interface for Karel's world and optional animation hooks.
pub trait Host {
    fn world(&mut self) -> &mut World;

    fn random(&mut self, probability: f64) -> bool {
        self.world().random(probability)
    }

    fn on_event(&mut self, _event: WorldEvent) -> Result<(), String> {
        Ok(())
    }
}

impl Host for World {
    fn world(&mut self) -> &mut World {
        self
    }
}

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

#[derive(Clone, Debug)]
pub struct RuntimeError {
    pub span: Span,
    pub message: String,
}

impl fmt::Display for RuntimeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{}:{}: {}",
            self.span.line, self.span.column, self.message
        )
    }
}

impl std::error::Error for RuntimeError {}

#[derive(Debug)]
pub enum RunError {
    Parse(Vec<Diagnostic>),
    Runtime(RuntimeError),
    Host(String),
}

impl fmt::Display for RunError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Parse(diagnostics) => {
                for (index, diagnostic) in diagnostics.iter().enumerate() {
                    if index != 0 {
                        formatter.write_str("\n")?;
                    }
                    write!(formatter, "{diagnostic}")?;
                }
                Ok(())
            }
            Self::Runtime(error) => write!(formatter, "{error}"),
            Self::Host(message) => write!(formatter, "world host failed: {message}"),
        }
    }
}

impl std::error::Error for RunError {}

pub fn run(source: &str, host: &mut impl Host) -> Result<(), RunError> {
    let program = parse(source).map_err(RunError::Parse)?;
    execute(&program, host)
}

pub fn execute(program: &Program, host: &mut impl Host) -> Result<(), RunError> {
    Machine::new(program).invoke("run", &[], Span::default(), host)?;
    Ok(())
}

#[derive(Clone, Debug, PartialEq)]
enum Value {
    Integer(i64),
    Real(f64),
    Boolean(bool),
    Color(Color),
    Unit,
}

impl Value {
    fn value_type(&self) -> Type {
        match self {
            Self::Integer(_) => Type::Integer,
            Self::Real(_) => Type::Real,
            Self::Boolean(_) => Type::Boolean,
            Self::Color(_) => Type::Color,
            Self::Unit => Type::Void,
        }
    }
}

#[derive(Clone)]
struct Local {
    ty: Type,
    value: Option<Value>,
}

struct Frame {
    scopes: Vec<HashMap<String, Local>>,
}

impl Frame {
    fn new() -> Self {
        Self {
            scopes: vec![HashMap::new()],
        }
    }

    fn push_scope(&mut self) {
        self.scopes.push(HashMap::new());
    }

    fn pop_scope(&mut self) {
        self.scopes.pop();
    }

    fn declare(
        &mut self,
        name: &str,
        ty: Type,
        value: Option<Value>,
        span: Span,
    ) -> Result<(), RunError> {
        let scope = self.scopes.last_mut().expect("a frame always has a scope");
        if scope.contains_key(name) {
            return Err(Machine::error(
                span,
                format!("duplicate local variable {name}"),
            ));
        }
        let value = value
            .map(|value| coerce(value, ty, span))
            .transpose()
            .map_err(|_| {
                Machine::error(span, format!("initializer for {name} has the wrong type"))
            })?;
        scope.insert(name.to_owned(), Local { ty, value });
        Ok(())
    }

    fn get(&self, name: &str, span: Span) -> Result<Value, RunError> {
        for scope in self.scopes.iter().rev() {
            if let Some(local) = scope.get(name) {
                return local.value.clone().ok_or_else(|| {
                    Machine::error(span, format!("local variable {name} is uninitialized"))
                });
            }
        }
        Err(Machine::error(
            span,
            format!("unknown local variable {name}"),
        ))
    }

    fn set(&mut self, name: &str, value: Value, span: Span) -> Result<(), RunError> {
        for scope in self.scopes.iter_mut().rev() {
            if let Some(local) = scope.get_mut(name) {
                local.value = Some(coerce(value, local.ty, span).map_err(|_| {
                    Machine::error(span, format!("assignment to {name} has the wrong type"))
                })?);
                return Ok(());
            }
        }
        Err(Machine::error(
            span,
            format!("unknown local variable {name}"),
        ))
    }
}

enum Flow {
    Continue,
    Return(Option<Value>),
}

struct Machine<'a> {
    program: &'a Program,
    steps: usize,
    call_depth: usize,
}

impl<'a> Machine<'a> {
    fn new(program: &'a Program) -> Self {
        Self {
            program,
            steps: 0,
            call_depth: 0,
        }
    }

    fn error(span: Span, message: impl Into<String>) -> RunError {
        RunError::Runtime(RuntimeError {
            span,
            message: message.into(),
        })
    }

    fn tick(&mut self, span: Span) -> Result<(), RunError> {
        self.steps += 1;
        if self.steps > 1_000_000 {
            return Err(Self::error(
                span,
                "execution exceeded the one-million-step limit",
            ));
        }
        Ok(())
    }

    fn invoke(
        &mut self,
        name: &str,
        arguments: &[Value],
        span: Span,
        host: &mut impl Host,
    ) -> Result<Value, RunError> {
        if self.call_depth >= 256 {
            return Err(Self::error(span, "method call depth exceeds 256"));
        }
        let method = self
            .program
            .methods
            .get(name)
            .cloned()
            .ok_or_else(|| Self::error(span, format!("unknown method {name}")))?;
        if method.parameters.len() != arguments.len() {
            return Err(Self::error(
                span,
                format!(
                    "{} expects {} argument(s), received {}",
                    method.name,
                    method.parameters.len(),
                    arguments.len()
                ),
            ));
        }
        let mut frame = Frame::new();
        for (parameter, value) in method.parameters.iter().zip(arguments) {
            let value = coerce(value.clone(), parameter.ty, parameter.span).map_err(|_| {
                Self::error(
                    parameter.span,
                    format!("argument for {} has the wrong type", parameter.name),
                )
            })?;
            frame.declare(&parameter.name, parameter.ty, Some(value), parameter.span)?;
        }
        self.call_depth += 1;
        let execution = self.statement(&method.body, &mut frame, host);
        self.call_depth -= 1;
        match (method.result, execution?) {
            (Type::Void, Flow::Continue | Flow::Return(None)) => Ok(Value::Unit),
            (Type::Void, Flow::Return(Some(_))) => Err(Self::error(
                method.span,
                format!("void method {} cannot return a value", method.name),
            )),
            (expected, Flow::Return(Some(value))) => coerce(value, expected, method.span),
            (_, Flow::Continue | Flow::Return(None)) => Err(Self::error(
                method.span,
                format!("method {} did not return a value", method.name),
            )),
        }
    }

    fn statement(
        &mut self,
        statement: &Statement,
        frame: &mut Frame,
        host: &mut impl Host,
    ) -> Result<Flow, RunError> {
        let span = match statement {
            Statement::Block(_, span)
            | Statement::Variable { span, .. }
            | Statement::Assign { span, .. }
            | Statement::Expression(_, span)
            | Statement::If { span, .. }
            | Statement::While { span, .. }
            | Statement::For { span, .. }
            | Statement::Return(_, span)
            | Statement::Empty(span) => *span,
        };
        self.tick(span)?;
        match statement {
            Statement::Block(statements, _) => {
                frame.push_scope();
                let result = self.block(statements, frame, host);
                frame.pop_scope();
                result
            }
            Statement::Variable {
                name,
                ty,
                initializer,
                span,
            } => {
                let value = initializer
                    .as_ref()
                    .map(|expression| self.expression(expression, frame, host))
                    .transpose()?;
                frame.declare(name, *ty, value, *span)?;
                Ok(Flow::Continue)
            }
            Statement::Assign {
                name,
                operator,
                value,
                span,
            } => {
                let right = self.expression(value, frame, host)?;
                let result = if operator == "=" {
                    right
                } else {
                    let left = frame.get(name, *span)?;
                    let normalized = if operator == "++" || operator == "--" {
                        if operator == "++" { "+" } else { "-" }
                    } else {
                        &operator[..operator.len() - 1]
                    };
                    arithmetic(normalized, left, right, *span)?
                };
                frame.set(name, result, *span)?;
                Ok(Flow::Continue)
            }
            Statement::Expression(expression, _) => {
                self.expression(expression, frame, host)?;
                Ok(Flow::Continue)
            }
            Statement::If {
                condition, yes, no, ..
            } => {
                let condition_value = self.expression(condition, frame, host)?;
                if Self::boolean(condition_value, condition.span())? {
                    self.statement(yes, frame, host)
                } else if let Some(no) = no {
                    self.statement(no, frame, host)
                } else {
                    Ok(Flow::Continue)
                }
            }
            Statement::While {
                condition,
                body,
                span,
            } => {
                loop {
                    let condition_value = self.expression(condition, frame, host)?;
                    if !Self::boolean(condition_value, condition.span())? {
                        break;
                    }
                    self.tick(*span)?;
                    if let flow @ Flow::Return(_) = self.statement(body, frame, host)? {
                        return Ok(flow);
                    }
                }
                Ok(Flow::Continue)
            }
            Statement::For {
                initializer,
                condition,
                update,
                body,
                span,
            } => self.for_loop(initializer, condition, update, body, *span, frame, host),
            Statement::Return(value, span) => {
                let value = value
                    .as_ref()
                    .map(|expression| self.expression(expression, frame, host))
                    .transpose()?;
                if let Some(value) = &value
                    && value.value_type() == Type::Void
                {
                    return Err(Self::error(*span, "cannot return a void expression"));
                }
                Ok(Flow::Return(value))
            }
            Statement::Empty(_) => Ok(Flow::Continue),
        }
    }

    fn block(
        &mut self,
        statements: &[Statement],
        frame: &mut Frame,
        host: &mut impl Host,
    ) -> Result<Flow, RunError> {
        for statement in statements {
            match self.statement(statement, frame, host)? {
                Flow::Continue => {}
                flow @ Flow::Return(_) => return Ok(flow),
            }
        }
        Ok(Flow::Continue)
    }

    fn for_loop(
        &mut self,
        initializer: &Option<Box<Statement>>,
        condition: &Option<Expression>,
        update: &Option<Box<Statement>>,
        body: &Statement,
        span: Span,
        frame: &mut Frame,
        host: &mut impl Host,
    ) -> Result<Flow, RunError> {
        frame.push_scope();
        let result = (|| {
            if let Some(initializer) = initializer
                && let Flow::Return(value) = self.statement(initializer, frame, host)?
            {
                return Ok(Flow::Return(value));
            }
            loop {
                if let Some(condition) = condition
                    && !Self::boolean(self.expression(condition, frame, host)?, condition.span())?
                {
                    break;
                }
                self.tick(span)?;
                if let flow @ Flow::Return(_) = self.statement(body, frame, host)? {
                    return Ok(flow);
                }
                if let Some(update) = update
                    && let Flow::Return(value) = self.statement(update, frame, host)?
                {
                    return Ok(Flow::Return(value));
                }
            }
            Ok(Flow::Continue)
        })();
        frame.pop_scope();
        result
    }

    fn expression(
        &mut self,
        expression: &Expression,
        frame: &mut Frame,
        host: &mut impl Host,
    ) -> Result<Value, RunError> {
        match expression {
            Expression::Integer(value, _) => Ok(Value::Integer(*value)),
            Expression::Real(value, _) => Ok(Value::Real(*value)),
            Expression::Boolean(value, _) => Ok(Value::Boolean(*value)),
            Expression::Color(value, _) => Ok(Value::Color(*value)),
            Expression::Name(name, span) => frame.get(name, *span),
            Expression::Call(name, arguments, span) => {
                let mut values = Vec::with_capacity(arguments.len());
                for argument in arguments {
                    values.push(self.expression(argument, frame, host)?);
                }
                self.call(name, &values, *span, host)
            }
            Expression::Unary {
                operator,
                value,
                span,
            } => {
                let value = self.expression(value, frame, host)?;
                match (operator.as_str(), value) {
                    ("!", Value::Boolean(value)) => Ok(Value::Boolean(!value)),
                    ("-", Value::Integer(value)) => {
                        Ok(Value::Integer(i64::from((value as i32).wrapping_neg())))
                    }
                    ("-", Value::Real(value)) => finite_real(-value, *span),
                    ("+", value @ (Value::Integer(_) | Value::Real(_))) => Ok(value),
                    ("!", _) => Err(Self::error(*span, "`!` requires a boolean value")),
                    ("-" | "+", _) => Err(Self::error(*span, "unary sign requires a number")),
                    _ => Err(Self::error(*span, "unsupported unary operator")),
                }
            }
            Expression::Binary {
                operator,
                left,
                right,
                span,
            } => {
                let left = self.expression(left, frame, host)?;
                if operator == "&&" {
                    let left_boolean = match &left {
                        Value::Boolean(value) => *value,
                        _ => return Err(Self::error(*span, "condition must have boolean type")),
                    };
                    if !left_boolean {
                        return Ok(Value::Boolean(false));
                    }
                }
                if operator == "||" {
                    let left_boolean = match &left {
                        Value::Boolean(value) => *value,
                        _ => return Err(Self::error(*span, "condition must have boolean type")),
                    };
                    if left_boolean {
                        return Ok(Value::Boolean(true));
                    }
                }
                let right = self.expression(right, frame, host)?;
                binary(operator, left, right, *span)
            }
        }
    }

    fn boolean(value: Value, span: Span) -> Result<bool, RunError> {
        match value {
            Value::Boolean(value) => Ok(value),
            _ => Err(Self::error(span, "condition must have boolean type")),
        }
    }

    fn call(
        &mut self,
        name: &str,
        arguments: &[Value],
        span: Span,
        host: &mut impl Host,
    ) -> Result<Value, RunError> {
        if let Some(condition) = self.condition(name, arguments, span, host)? {
            return Ok(Value::Boolean(condition));
        }
        match name {
            "move" => {
                require_arity(name, arguments, 0, span)?;
                self.move_robot(span, host)?;
                Ok(Value::Unit)
            }
            "turnLeft" => {
                require_arity(name, arguments, 0, span)?;
                self.turn(false, span, host)?;
                Ok(Value::Unit)
            }
            "putBeeper" => {
                require_arity(name, arguments, 0, span)?;
                self.put_beeper(span, host)?;
                Ok(Value::Unit)
            }
            "pickBeeper" => {
                require_arity(name, arguments, 0, span)?;
                self.pick_beeper(span, host)?;
                Ok(Value::Unit)
            }
            "turnRight" | "turnAround" | "paintCorner" => {
                if !self.program.super_karel {
                    return Err(Self::error(span, format!("{name} requires SuperKarel")));
                }
                match name {
                    "turnRight" => {
                        require_arity(name, arguments, 0, span)?;
                        self.turn(true, span, host)?;
                        Ok(Value::Unit)
                    }
                    "turnAround" => {
                        require_arity(name, arguments, 0, span)?;
                        self.turn(false, span, host)?;
                        self.turn(false, span, host)?;
                        Ok(Value::Unit)
                    }
                    "paintCorner" => {
                        require_arity(name, arguments, 1, span)?;
                        let Value::Color(color) = &arguments[0] else {
                            return Err(Self::error(span, "paintCorner expects a Color"));
                        };
                        let color = *color;
                        let position = host.world().robot;
                        host.world()
                            .set_corner_color(position, (color != Color::NoColor).then_some(color))
                            .map_err(|error| Self::error(span, error.message))?;
                        self.event(
                            host,
                            WorldEvent::Painted {
                                position,
                                color: (color != Color::NoColor).then_some(color),
                            },
                            span,
                        )?;
                        Ok(Value::Unit)
                    }
                    _ => unreachable!(),
                }
            }
            "random" => {
                if !self.program.super_karel {
                    return Err(Self::error(span, "random requires SuperKarel"));
                }
                let probability = match arguments {
                    [] => 0.5,
                    [Value::Real(probability)] => *probability,
                    [Value::Integer(probability)] => *probability as f64,
                    _ => {
                        return Err(Self::error(
                            span,
                            "random expects zero or one numeric argument",
                        ));
                    }
                };
                if !(0.0..=1.0).contains(&probability) {
                    return Err(Self::error(
                        span,
                        "random probability must be between 0 and 1",
                    ));
                }
                Ok(Value::Boolean(host.random(probability)))
            }
            _ => {
                let method = self.program.methods.get(name).cloned().ok_or_else(|| {
                    Self::error(span, format!("unknown command or method {name}"))
                })?;
                if method.parameters.len() != arguments.len() {
                    return Err(Self::error(
                        span,
                        format!(
                            "{} expects {} argument(s), received {}",
                            method.name,
                            method.parameters.len(),
                            arguments.len()
                        ),
                    ));
                }
                self.invoke(name, arguments, span, host)
            }
        }
    }

    fn condition(
        &self,
        name: &str,
        arguments: &[Value],
        span: Span,
        host: &mut impl Host,
    ) -> Result<Option<bool>, RunError> {
        let world = host.world();
        let value = match name {
            "frontIsClear" => Some(world.front_is_clear()),
            "frontIsBlocked" => Some(!world.front_is_clear()),
            "leftIsClear" => Some(world.left_is_clear()),
            "leftIsBlocked" => Some(!world.left_is_clear()),
            "rightIsClear" => Some(world.right_is_clear()),
            "rightIsBlocked" => Some(!world.right_is_clear()),
            "beepersPresent" => Some(world.beepers_at(world.robot) > 0),
            "noBeepersPresent" => Some(world.beepers_at(world.robot) == 0),
            "beepersInBag" => Some(world.beeper_bag.is_none_or(|count| count > 0)),
            "noBeepersInBag" => Some(world.beeper_bag == Some(0)),
            "facingNorth" => Some(world.direction == Direction::North),
            "facingSouth" => Some(world.direction == Direction::South),
            "facingEast" => Some(world.direction == Direction::East),
            "facingWest" => Some(world.direction == Direction::West),
            "notFacingNorth" => Some(world.direction != Direction::North),
            "notFacingSouth" => Some(world.direction != Direction::South),
            "notFacingEast" => Some(world.direction != Direction::East),
            "notFacingWest" => Some(world.direction != Direction::West),
            "cornerColorIs" => {
                if !self.program.super_karel {
                    return Err(Self::error(span, "cornerColorIs requires SuperKarel"));
                }
                require_arity(name, arguments, 1, span)?;
                let Value::Color(color) = &arguments[0] else {
                    return Err(Self::error(span, "cornerColorIs expects a Color"));
                };
                let color = *color;
                Some(if color == Color::NoColor {
                    world.color_at(world.robot).is_none()
                } else {
                    world.color_at(world.robot) == Some(color)
                })
            }
            _ => None,
        };
        if value.is_some() {
            require_arity(
                name,
                arguments,
                if name == "cornerColorIs" { 1 } else { 0 },
                span,
            )?;
        }
        Ok(value)
    }

    fn move_robot(&mut self, span: Span, host: &mut impl Host) -> Result<(), RunError> {
        let world = host.world();
        if !world.front_is_clear() {
            return Err(Self::error(span, "Karel cannot move through a wall"));
        }
        let from = world.robot;
        let direction = world.direction;
        let to = World::neighbor(from, direction)
            .ok_or_else(|| Self::error(span, "Karel cannot move outside the world"))?;
        world.robot = to;
        self.event(host, WorldEvent::Moved { from, to }, span)
    }

    fn turn(&mut self, right: bool, span: Span, host: &mut impl Host) -> Result<(), RunError> {
        let world = host.world();
        world.direction = if right {
            world.direction.right()
        } else {
            world.direction.left()
        };
        let direction = world.direction;
        self.event(host, WorldEvent::Turned { direction }, span)
    }

    fn put_beeper(&mut self, span: Span, host: &mut impl Host) -> Result<(), RunError> {
        let world = host.world();
        if world.beeper_bag == Some(0) {
            return Err(Self::error(span, "Karel's beeper bag is empty"));
        }
        let position = world.robot;
        let current = world.beepers_at(position);
        let next = current
            .checked_add(1)
            .ok_or_else(|| Self::error(span, "beeper pile count overflowed"))?;
        if let Some(bag) = &mut world.beeper_bag {
            *bag -= 1;
        }
        world.beepers.insert(position, next);
        self.event(host, WorldEvent::PutBeeper { position }, span)
    }

    fn pick_beeper(&mut self, span: Span, host: &mut impl Host) -> Result<(), RunError> {
        let world = host.world();
        let position = world.robot;
        let current = world.beepers_at(position);
        if current == 0 {
            return Err(Self::error(span, "there is no beeper on this corner"));
        }
        let bag = world.beeper_bag.unwrap_or(0);
        let next_bag = if world.beeper_bag.is_some() {
            Some(
                bag.checked_add(1)
                    .ok_or_else(|| Self::error(span, "Karel's beeper bag count overflowed"))?,
            )
        } else {
            None
        };
        if current == 1 {
            world.beepers.remove(&position);
        } else {
            world.beepers.insert(position, current - 1);
        }
        world.beeper_bag = next_bag;
        self.event(host, WorldEvent::PickedBeeper { position }, span)
    }

    fn event(&self, host: &mut impl Host, event: WorldEvent, span: Span) -> Result<(), RunError> {
        host.on_event(event)
            .map_err(|message| Self::error(span, format!("world event handler failed: {message}")))
    }
}

fn is_builtin(name: &str) -> bool {
    matches!(
        name,
        "move"
            | "turnLeft"
            | "turnRight"
            | "turnAround"
            | "putBeeper"
            | "pickBeeper"
            | "frontIsClear"
            | "frontIsBlocked"
            | "leftIsClear"
            | "leftIsBlocked"
            | "rightIsClear"
            | "rightIsBlocked"
            | "beepersPresent"
            | "noBeepersPresent"
            | "beepersInBag"
            | "noBeepersInBag"
            | "facingNorth"
            | "facingSouth"
            | "facingEast"
            | "facingWest"
            | "notFacingNorth"
            | "notFacingSouth"
            | "notFacingEast"
            | "notFacingWest"
            | "random"
            | "paintCorner"
            | "cornerColorIs"
    )
}

fn require_arity(
    name: &str,
    arguments: &[Value],
    expected: usize,
    span: Span,
) -> Result<(), RunError> {
    if arguments.len() == expected {
        Ok(())
    } else {
        Err(Machine::error(
            span,
            format!(
                "{name} expects {expected} argument(s), received {}",
                arguments.len()
            ),
        ))
    }
}

fn finite_real(value: f64, span: Span) -> Result<Value, RunError> {
    if value.is_finite() {
        Ok(Value::Real(value))
    } else {
        Err(Machine::error(span, "numeric result is not finite"))
    }
}

fn coerce(value: Value, expected: Type, span: Span) -> Result<Value, RunError> {
    match (expected, value) {
        (Type::Real, Value::Integer(value)) => Ok(Value::Real(value as f64)),
        (expected, value) if expected == value.value_type() => Ok(value),
        _ => Err(Machine::error(span, "value has the wrong type")),
    }
}

fn numeric(value: Value, span: Span) -> Result<(f64, bool), RunError> {
    match value {
        Value::Integer(value) => Ok((value as f64, true)),
        Value::Real(value) => Ok((value, false)),
        _ => Err(Machine::error(span, "numeric value required")),
    }
}

fn arithmetic(operator: &str, left: Value, right: Value, span: Span) -> Result<Value, RunError> {
    match (operator, &left, &right) {
        ("+", Value::Integer(left), Value::Integer(right)) => Ok(Value::Integer(i64::from(
            (*left as i32).wrapping_add(*right as i32),
        ))),
        ("-", Value::Integer(left), Value::Integer(right)) => Ok(Value::Integer(i64::from(
            (*left as i32).wrapping_sub(*right as i32),
        ))),
        ("*", Value::Integer(left), Value::Integer(right)) => Ok(Value::Integer(i64::from(
            (*left as i32).wrapping_mul(*right as i32),
        ))),
        ("/", Value::Integer(left), Value::Integer(right)) => {
            let (left, right) = (*left as i32, *right as i32);
            if right == 0 {
                Err(Machine::error(span, "integer division by zero"))
            } else if left == i32::MIN && right == -1 {
                Ok(Value::Integer(i64::from(i32::MIN)))
            } else {
                Ok(Value::Integer(i64::from(left / right)))
            }
        }
        ("%", Value::Integer(left), Value::Integer(right)) => {
            let (left, right) = (*left as i32, *right as i32);
            if right == 0 {
                Err(Machine::error(span, "integer remainder by zero"))
            } else if left == i32::MIN && right == -1 {
                Ok(Value::Integer(0))
            } else {
                Ok(Value::Integer(i64::from(left % right)))
            }
        }
        _ => {
            let (left, left_integer) = numeric(left, span)?;
            let (right, right_integer) = numeric(right, span)?;
            let value = match operator {
                "+" => left + right,
                "-" => left - right,
                "*" => left * right,
                "/" if right != 0.0 => left / right,
                "/" => return Err(Machine::error(span, "division by zero")),
                "%" if right != 0.0 => left % right,
                "%" => return Err(Machine::error(span, "remainder by zero")),
                _ => {
                    return Err(Machine::error(
                        span,
                        format!("unknown arithmetic operator {operator}"),
                    ));
                }
            };
            if left_integer && right_integer && operator != "/" && operator != "%" {
                if value < i64::MIN as f64 || value >= i64::MAX as f64 {
                    return Err(Machine::error(span, "integer arithmetic overflowed"));
                }
                Ok(Value::Integer(value as i64))
            } else {
                finite_real(value, span)
            }
        }
    }
}

fn binary(operator: &str, left: Value, right: Value, span: Span) -> Result<Value, RunError> {
    match operator {
        "&&" | "||" => {
            let (Value::Boolean(left), Value::Boolean(right)) = (left, right) else {
                return Err(Machine::error(span, "logical operators require booleans"));
            };
            Ok(Value::Boolean(if operator == "&&" {
                left && right
            } else {
                left || right
            }))
        }
        "==" | "!=" => {
            let equal = match (&left, &right) {
                (Value::Integer(left), Value::Real(right)) => (*left as f64) == *right,
                (Value::Real(left), Value::Integer(right)) => *left == (*right as f64),
                _ => left == right,
            };
            Ok(Value::Boolean(if operator == "==" {
                equal
            } else {
                !equal
            }))
        }
        "<" | "<=" | ">" | ">=" => {
            let (left, _) = numeric(left, span)?;
            let (right, _) = numeric(right, span)?;
            let result = match operator {
                "<" => left < right,
                "<=" => left <= right,
                ">" => left > right,
                ">=" => left >= right,
                _ => unreachable!(),
            };
            Ok(Value::Boolean(result))
        }
        "+" | "-" | "*" | "/" | "%" => arithmetic(operator, left, right, span),
        _ => Err(Machine::error(
            span,
            format!("unknown binary operator {operator}"),
        )),
    }
}
