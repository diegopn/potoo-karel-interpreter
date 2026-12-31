use super::operators::binary;
use super::*;

impl<'a> Machine<'a> {
    pub(super) fn expression(
        &mut self,
        expression: &Expression,
        frame: &mut Frame<'_>,
        host: &mut impl Host,
    ) -> Result<Value, RunError> {
        match expression {
            Expression::Integer(value, _) => Ok(Value::Integer(*value)),
            Expression::Real(value, _) => Ok(Value::Real(*value)),
            Expression::Boolean(value, _) => Ok(Value::Boolean(*value)),
            Expression::Color(value, _) => Ok(Value::Color(*value)),
            Expression::Name(name, span) => frame.get_name(name, *span, true),
            Expression::Call(name, arguments, span) => {
                // The immutable program has already been validated by execute.
                if let [argument] = arguments.as_slice() {
                    let value = self.expression(argument, frame, host)?;
                    return self.call(name, std::slice::from_ref(&value), *span, host);
                }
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
                    ("-", Value::Real(value)) => Ok(Value::Real(-value)),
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

    pub(super) fn boolean(value: Value, span: Span) -> Result<bool, RunError> {
        match value {
            Value::Boolean(value) => Ok(value),
            _ => Err(Self::error(span, "condition must have boolean type")),
        }
    }
}
