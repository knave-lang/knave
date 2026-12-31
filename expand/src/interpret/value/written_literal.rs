use std::rc::Rc;

use super::{BooleanSymbols, Value};
use crate::core::Literal;
use crate::diagnostic::Diagnostic;
use crate::reader::{Form, FormKind};
use crate::source::Span;

pub struct WrittenLiteral<'l> {
    literal: &'l Literal,
    span: Span,
}

impl<'l> WrittenLiteral<'l> {
    pub fn new(literal: &'l Literal, span: Span) -> Self {
        Self { literal, span }
    }

    pub fn value_with<'s>(
        self,
        symbols: impl FnOnce() -> Result<&'s BooleanSymbols, Diagnostic>,
    ) -> Result<Value, Diagnostic> {
        match self.literal {
            Literal::Number(number) => Ok(self.form(FormKind::Number(number.clone()))),
            Literal::String(text) => Ok(self.form(FormKind::String(Rc::clone(text)))),
            Literal::Bool(true) => Ok(symbols()?.written_true(self.span)),
            Literal::Bool(false) => Ok(symbols()?.written_false(self.span)),
        }
    }

    fn form(&self, kind: FormKind) -> Value {
        Value::Form(Form::new(kind, self.span))
    }
}

#[cfg(test)]
mod tests {
    use super::WrittenLiteral;
    use crate::core::Literal;
    use crate::interpret::BooleanSymbols;
    use crate::scope::ScopeSet;
    use crate::source::{SourceId, Span};

    #[test]
    fn a_boolean_literal_keeps_its_value() {
        let symbols = BooleanSymbols::new(&ScopeSet::default());
        let span = Span::new(SourceId::new(0), 0..5);
        for written in [true, false] {
            let literal = Literal::Bool(written);
            let read = WrittenLiteral::new(&literal, span).value_with(|| Ok(&symbols));
            let value = read.expect("the symbols are at hand");
            assert_eq!(value.as_boolean(), Some(written));
        }
    }
}
