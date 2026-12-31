use crate::diagnostic::Diagnostic;
use crate::interpret::arguments::Arguments;
use crate::interpret::{ExpansionCallbacks, Value};
use crate::source::Span;

pub struct PlacementOperations<'a> {
    arguments: &'a Arguments<'a>,
}

impl<'a> PlacementOperations<'a> {
    pub fn new(arguments: &'a Arguments<'a>) -> Self {
        Self { arguments }
    }

    pub fn pinned_at(&self) -> Result<Value, Diagnostic> {
        let place = self.arguments.form(0)?.span();
        let pinned = Span::new(place.source().pinned(), place.range());
        Ok(Value::Form(self.arguments.form(1)?.located_at(pinned)))
    }

    pub fn located(
        &self,
        callbacks: Option<&mut dyn ExpansionCallbacks>,
    ) -> Result<Value, Diagnostic> {
        let place = self.arguments.form(0)?.span();
        let form = self.arguments.form(1)?.located_at(place);
        if let Some(callbacks) = callbacks {
            callbacks.keep_place(place);
        }
        Ok(Value::Form(form))
    }
}

#[cfg(test)]
mod tests {
    use super::PlacementOperations;
    use crate::core::Declaration;
    use crate::diagnostic::Diagnostic;
    use crate::interpret::builtins::builtin_fixture::BuiltinFixture;
    use crate::interpret::{ExpansionCallbacks, Value};
    use crate::reader::{Form, FormKind, Symbol};
    use crate::source::{SourceId, Span};

    #[derive(Default)]
    struct KeptPlaces {
        places: Vec<Span>,
    }

    impl ExpansionCallbacks for KeptPlaces {
        fn expand_call(&mut self, _call: Form) -> Result<Option<Form>, Diagnostic> {
            Ok(None)
        }

        fn set_macro_step_limit(&mut self, _limit: u64) {}

        fn declare_definition(&mut self, _name: Form, _declaration: Declaration) {}

        fn require_module(&mut self, path: &Symbol, _span: Span) -> Result<Symbol, Diagnostic> {
            Ok(path.clone())
        }

        fn keep_place(&mut self, place: Span) {
            self.places.push(place);
        }
    }

    struct PlacementFixture;

    impl PlacementFixture {
        fn place() -> Span {
            Span::new(SourceId::new(1), 4..9)
        }

        fn located(callbacks: Option<&mut dyn ExpansionCallbacks>) -> Span {
            let place = Value::Form(Form::new(
                FormKind::Symbol(Symbol::new("here")),
                Self::place(),
            ));
            let arguments =
                BuiltinFixture::arguments(&[place, BuiltinFixture::symbol("moved")], 10);
            match PlacementOperations::new(&arguments).located(callbacks) {
                Ok(Value::Form(form)) => form.span(),
                _ => panic!("located returns a form"),
            }
        }
    }

    #[test]
    fn a_pinned_form_keeps_its_kind_and_takes_the_pinned_place() {
        let moved = BuiltinFixture::symbol("moved");
        let place = Value::Form(Form::new(
            FormKind::Symbol(Symbol::new("here")),
            PlacementFixture::place(),
        ));
        let arguments = BuiltinFixture::arguments(&[place, moved], 10);
        let Ok(Value::Form(form)) = PlacementOperations::new(&arguments).pinned_at() else {
            panic!("pinned-at returns a form");
        };
        let place = PlacementFixture::place();
        assert_eq!(form.to_string(), "moved");
        assert_eq!(
            form.span(),
            Span::new(place.source().pinned(), place.range())
        );
    }

    #[test]
    fn a_located_form_takes_the_place_without_a_running_call() {
        assert_eq!(PlacementFixture::located(None), PlacementFixture::place());
    }

    #[test]
    fn a_located_form_asks_the_running_call_to_keep_its_place() {
        let mut kept = KeptPlaces::default();
        PlacementFixture::located(Some(&mut kept));
        assert_eq!(kept.places, [PlacementFixture::place()]);
    }
}
