use super::*;

struct Signature {
    result: Type,
    parameters: Vec<Type>,
}

fn signature(program: &Program, name: &str, span: Span) -> Result<Signature, RunError> {
    use Type::*;
    let builtin = match name {
        "move" | "turnLeft" | "putBeeper" | "pickBeeper" => Some((Void, vec![])),
        "turnRight" | "turnAround" if program.super_karel => Some((Void, vec![])),
        "frontIsClear" | "frontIsBlocked" | "leftIsClear" | "leftIsBlocked" | "rightIsClear"
        | "rightIsBlocked" | "beepersPresent" | "noBeepersPresent" | "beepersInBag"
        | "noBeepersInBag" | "facingNorth" | "facingSouth" | "facingEast" | "facingWest"
        | "notFacingNorth" | "notFacingSouth" | "notFacingEast" | "notFacingWest" => {
            Some((Boolean, vec![]))
        }
        "paintCorner" if program.super_karel => Some((Void, vec![Color])),
        "cornerColorIs" if program.super_karel => Some((Boolean, vec![Color])),
        "random" if program.super_karel => Some((Boolean, vec![])),
        _ => None,
    };
    if let Some((result, parameters)) = builtin {
        return Ok(Signature { result, parameters });
    }
    let method = program
        .methods
        .get(name)
        .ok_or_else(|| Machine::error(span, format!("unknown command or method {name}")))?;
    Ok(Signature {
        result: method.result,
        parameters: method
            .parameters
            .iter()
            .map(|parameter| parameter.ty)
            .collect(),
    })
}

fn call_signature(
    program: &Program,
    name: &str,
    count: usize,
    span: Span,
) -> Result<Signature, RunError> {
    if name == "random" && program.super_karel {
        if count > 1 {
            return Err(Machine::error(
                span,
                "random expects zero or one numeric argument",
            ));
        }
        return Ok(Signature {
            result: Type::Boolean,
            parameters: if count == 1 { vec![Type::Real] } else { vec![] },
        });
    }
    let signature = signature(program, name, span)?;
    if signature.parameters.len() != count {
        return Err(Machine::error(
            span,
            format!(
                "{name} expects {} argument(s), received {count}",
                signature.parameters.len()
            ),
        ));
    }
    Ok(signature)
}

fn numeric(ty: Type) -> bool {
    matches!(ty, Type::Integer | Type::Real)
}

fn accepts(expected: Type, actual: Type) -> bool {
    expected == actual || (expected == Type::Real && actual == Type::Integer)
}

pub(super) fn validate_call(
    program: &Program,
    name: &str,
    count: usize,
    span: Span,
) -> Result<(), RunError> {
    call_signature(program, name, count, span).map(|_| ())
}

pub(super) fn validate(program: &Program) -> Result<(), RunError> {
    let mut methods: Vec<_> = program.methods.values().collect();
    methods.sort_by_key(|method| (method.span.line, method.span.column));
    for method in methods {
        let mut validation = Validation {
            program,
            scopes: vec![HashMap::new()],
            result: method.result,
            is_static: method.is_static,
        };
        for parameter in &method.parameters {
            validation.declare(&parameter.name, parameter.ty, true, parameter.span)?;
        }
        let returns = validation.statement(&method.body)?;
        if method.result != Type::Void && !returns {
            return Err(Machine::error(
                method.span,
                format!(
                    "method {} may finish without returning a value",
                    method.name
                ),
            ));
        }
    }
    Ok(())
}

#[derive(Clone, Copy)]
struct Local {
    ty: Type,
    initialized: bool,
}

struct Validation<'a> {
    program: &'a Program,
    scopes: Vec<HashMap<String, Local>>,
    result: Type,
    is_static: bool,
}

impl Validation<'_> {
    fn local(&self, name: &str) -> Option<Local> {
        self.scopes
            .iter()
            .rev()
            .find_map(|scope| scope.get(name).copied())
    }

    fn declare(
        &mut self,
        name: &str,
        ty: Type,
        initialized: bool,
        span: Span,
    ) -> Result<(), RunError> {
        if self.local(name).is_some() {
            return Err(Machine::error(
                span,
                format!("duplicate local variable {name}"),
            ));
        }
        self.scopes
            .last_mut()
            .unwrap()
            .insert(name.to_owned(), Local { ty, initialized });
        Ok(())
    }

    fn initialize(&mut self, name: &str) {
        if let Some(local) = self
            .scopes
            .iter_mut()
            .rev()
            .find_map(|scope| scope.get_mut(name))
        {
            local.initialized = true;
        }
    }

    fn intersect(&mut self, other: &[HashMap<String, Local>]) {
        for (scope, other) in self.scopes.iter_mut().zip(other) {
            for (name, local) in scope {
                local.initialized &= other.get(name).is_some_and(|value| value.initialized);
            }
        }
    }

    fn expect(&self, actual: Type, expected: Type, span: Span) -> Result<(), RunError> {
        if accepts(expected, actual) {
            Ok(())
        } else {
            Err(Machine::error(
                span,
                format!("expected {expected:?}, found {actual:?}"),
            ))
        }
    }

    fn expression(&self, expression: &Expression) -> Result<Type, RunError> {
        use Type::*;
        let span = expression.span();
        let ty = match expression {
            Expression::Integer(..) => Integer,
            Expression::Real(..) => Real,
            Expression::Boolean(..) => Boolean,
            Expression::Color(..) => Color,
            Expression::Name(name, _) => match self.local(name) {
                Some(local) if local.initialized => local.ty,
                Some(_) => {
                    return Err(Machine::error(
                        span,
                        format!("local variable {name} is uninitialized"),
                    ));
                }
                None if super::Color::from_name(name).is_some() => Color,
                None => {
                    return Err(Machine::error(
                        span,
                        format!("unknown local variable {name}"),
                    ));
                }
            },
            Expression::Call(name, arguments, _) => {
                if self.is_static
                    && match self.program.methods.get(name) {
                        Some(method) => !method.is_static,
                        None => is_builtin(name),
                    }
                {
                    return Err(Machine::error(
                        span,
                        format!("instance method {name} cannot be called from a static method"),
                    ));
                }
                let signature = call_signature(self.program, name, arguments.len(), span)?;
                for (argument, expected) in arguments.iter().zip(signature.parameters) {
                    self.expect(self.expression(argument)?, expected, argument.span())?;
                }
                signature.result
            }
            Expression::Unary {
                operator, value, ..
            } => {
                let value = self.expression(value)?;
                match operator.as_str() {
                    "!" if value == Boolean => Boolean,
                    "+" | "-" if numeric(value) => value,
                    _ => return Err(Machine::error(span, "invalid unary operand type")),
                }
            }
            Expression::Binary {
                operator,
                left,
                right,
                ..
            } => {
                let left = self.expression(left)?;
                let right = self.expression(right)?;
                match operator.as_str() {
                    "&&" | "||" if left == Boolean && right == Boolean => Boolean,
                    "==" | "!="
                        if left != Void
                            && right != Void
                            && (left == right || numeric(left) && numeric(right)) =>
                    {
                        Boolean
                    }
                    "<" | "<=" | ">" | ">=" if numeric(left) && numeric(right) => Boolean,
                    "+" | "-" | "*" | "/" | "%" if numeric(left) && numeric(right) => {
                        if left == Real || right == Real {
                            Real
                        } else {
                            Integer
                        }
                    }
                    _ => {
                        return Err(Machine::error(
                            span,
                            format!("incompatible operands for {operator}"),
                        ));
                    }
                }
            }
        };
        Ok(ty)
    }

    fn body(&mut self, statement: &Statement) -> Result<bool, RunError> {
        if let Statement::Variable { span, .. } = statement {
            return Err(Machine::error(
                *span,
                "a local declaration requires a block",
            ));
        }
        self.statement(statement)
    }

    fn statement(&mut self, statement: &Statement) -> Result<bool, RunError> {
        use Type::*;
        match statement {
            Statement::Block(statements, _) => {
                self.scopes.push(HashMap::new());
                let mut returns = false;
                for statement in statements {
                    returns |= self.statement(statement)?;
                }
                self.scopes.pop();
                Ok(returns)
            }
            Statement::Variable {
                name,
                ty,
                initializer,
                span,
            } => {
                if let Some(value) = initializer {
                    self.expect(self.expression(value)?, *ty, value.span())?;
                }
                self.declare(name, *ty, initializer.is_some(), *span)?;
                Ok(false)
            }
            Statement::Assign {
                name,
                operator,
                value,
                span,
            } => {
                let local = self.local(name).ok_or_else(|| {
                    Machine::error(*span, format!("unknown local variable {name}"))
                })?;
                let value_ty = self.expression(value)?;
                if operator == "=" {
                    self.expect(value_ty, local.ty, *span)?;
                } else if !local.initialized || !numeric(local.ty) || !numeric(value_ty) {
                    return Err(Machine::error(
                        *span,
                        "compound assignment requires initialized numeric operands",
                    ));
                }
                self.initialize(name);
                Ok(false)
            }
            Statement::Expression(expression, _) => {
                self.expression(expression)?;
                if !matches!(expression, Expression::Call(..)) {
                    return Err(Machine::error(
                        expression.span(),
                        "only method calls may be used as statements",
                    ));
                }
                Ok(false)
            }
            Statement::If {
                condition, yes, no, ..
            } => {
                self.expect(self.expression(condition)?, Boolean, condition.span())?;
                let before = self.scopes.clone();
                let yes_returns = self.body(yes)?;
                let yes_scopes = self.scopes.clone();
                self.scopes = before;
                let no_returns = match no {
                    Some(no) => self.body(no)?,
                    None => false,
                };
                if no_returns && !yes_returns {
                    self.scopes = yes_scopes;
                } else if !yes_returns {
                    self.intersect(&yes_scopes);
                }
                Ok(yes_returns && no_returns)
            }
            Statement::While {
                condition, body, ..
            } => {
                self.expect(self.expression(condition)?, Boolean, condition.span())?;
                let before = self.scopes.clone();
                self.body(body)?;
                self.scopes = before;
                Ok(matches!(condition, Expression::Boolean(true, _)))
            }
            Statement::For {
                initializer,
                condition,
                update,
                body,
                ..
            } => {
                self.scopes.push(HashMap::new());
                if let Some(initializer) = initializer {
                    self.statement(initializer)?;
                }
                if let Some(condition) = condition {
                    self.expect(self.expression(condition)?, Boolean, condition.span())?;
                }
                let before = self.scopes.clone();
                self.body(body)?;
                if let Some(update) = update {
                    self.statement(update)?;
                }
                self.scopes = before;
                self.scopes.pop();
                Ok(condition.is_none() || matches!(condition, Some(Expression::Boolean(true, _))))
            }
            Statement::Return(value, span) => {
                match (self.result, value) {
                    (Void, None) => {}
                    (Void, Some(_)) | (_, None) => {
                        return Err(Machine::error(*span, "return type does not match method"));
                    }
                    (expected, Some(value)) => {
                        let actual = self.expression(value)?;
                        if actual == Void {
                            return Err(Machine::error(*span, "cannot return a void expression"));
                        }
                        self.expect(actual, expected, *span)?;
                    }
                }
                Ok(true)
            }
            Statement::Empty(_) => Ok(false),
        }
    }
}
