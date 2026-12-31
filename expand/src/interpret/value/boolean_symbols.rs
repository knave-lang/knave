use super::Value;
use crate::reader::{Form, FormKind, Symbol};
use crate::scope::ScopeSet;
use crate::source::{SourceId, Span};

pub struct BooleanSymbols {
    when_true: Form,
    when_false: Form,
}

impl BooleanSymbols {
    pub fn new(scopes: &ScopeSet) -> Self {
        Self {
            when_true: Self::symbol("true", scopes),
            when_false: Self::symbol("false", scopes),
        }
    }

    fn symbol(name: &str, scopes: &ScopeSet) -> Form {
        let symbol = Symbol::with_scopes(name, scopes.clone());
        let unplaced = Span::new(SourceId::new(0), 0..0);
        Form::new(FormKind::Symbol(symbol), unplaced)
    }

    pub fn written_true(&self, span: Span) -> Value {
        Value::WrittenBool(true, self.when_true.clone().located_at(span))
    }

    pub fn written_false(&self, span: Span) -> Value {
        Value::WrittenBool(false, self.when_false.clone().located_at(span))
    }
}

#[cfg(test)]
mod tests {
    use super::BooleanSymbols;
    use crate::reader::{Form, Symbol};
    use crate::scope::ScopeSet;
    use crate::source::{SourceId, Span};

    #[test]
    fn a_written_boolean_is_also_the_symbol_at_its_place() {
        let span = Span::new(SourceId::new(0), 3..7);
        let written = BooleanSymbols::new(&ScopeSet::default()).written_true(span);
        assert_eq!(written.as_boolean(), Some(true));
        let form = written.as_form().expect("a written boolean has a form");
        assert_eq!(Form::as_symbol(form).map(Symbol::name), Some("true"));
        assert_eq!(form.span(), span);
    }
}
