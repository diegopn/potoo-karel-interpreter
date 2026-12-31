use std::{
    collections::HashMap,
    sync::{Arc, OnceLock},
};

use super::{Color, Diagnostic, Span, is_builtin};

mod lexer;
mod parser;

pub use parser::parse;

#[derive(Clone, Debug)]
pub struct Program {
    pub(super) super_karel: bool,
    pub(super) methods: HashMap<String, Arc<Method>>,
    pub(super) validated: OnceLock<()>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Type {
    Void,
    Integer,
    Real,
    Boolean,
    Color,
}

#[derive(Clone, Debug)]
pub(super) struct Parameter {
    pub(super) name: String,
    pub(super) ty: Type,
    pub(super) span: Span,
}

#[derive(Clone, Debug)]
pub(super) struct Method {
    pub(super) name: String,
    pub(super) public: bool,
    pub(super) is_static: bool,
    pub(super) result: Type,
    pub(super) parameters: Vec<Parameter>,
    pub(super) body: Statement,
    pub(super) span: Span,
}

#[derive(Clone, Debug)]
pub(super) enum Statement {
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
pub(super) enum Expression {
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
    pub(super) fn span(&self) -> Span {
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
