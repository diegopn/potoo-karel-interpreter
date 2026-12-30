use super::operators::arithmetic;
use super::*;

impl<'a> Machine<'a> {
    pub(super) fn statement<'scope>(
        &mut self,
        statement: &'scope Statement,
        frame: &mut Frame<'scope>,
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
                frame.set(name, result, operator != "=", *span)?;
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

    fn block<'scope>(
        &mut self,
        statements: &'scope [Statement],
        frame: &mut Frame<'scope>,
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

    fn for_loop<'scope>(
        &mut self,
        initializer: &'scope Option<Box<Statement>>,
        condition: &'scope Option<Expression>,
        update: &'scope Option<Box<Statement>>,
        body: &'scope Statement,
        span: Span,
        frame: &mut Frame<'scope>,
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
}
