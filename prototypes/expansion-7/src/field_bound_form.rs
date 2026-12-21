use crate::expansion::Expansion;
use crate::requests::Handled;
use crate::root::Expander;
use crate::state::bindings::Binding;
use crate::syntax::{Diagnostic, Expr, Form};
use crate::views::NameResolution;

pub struct FieldBoundForm<'e, 's> {
    expansion: &'e mut Expansion<'s>,
}

impl<'e, 's> FieldBoundForm<'e, 's> {
    pub fn new(expansion: &'e mut Expansion<'s>) -> Self {
        Self { expansion }
    }

    pub fn lower(self, field: &str, bound: &Form) -> Result<Option<Expr>, Diagnostic> {
        match NameResolution.handle(self.expansion).resolve(field) {
            Some(Binding::Global(_)) => Expander::over(self.expansion).lower_type(bound).map(Some),
            _ => Ok(None),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::FieldBoundForm;
    use crate::expansion::Expansion;
    use crate::requests::{Handled, ModuleLoading, Source};
    use crate::state::bindings::{Binding, BindingTable};
    use crate::state::modules::{ModuleRegistry, SourceMap};
    use crate::syntax::{Expr, Form};

    struct HolderFixture;

    impl HolderFixture {
        fn bound() -> Form {
            Form::list(vec![Form::symbol("where"), Form::Number(3)])
        }

        fn lowered(field: &str, binding: Option<Binding>) -> Option<Expr> {
            let mut sources = SourceMap::default();
            let mut expansion = Expansion::new(&mut sources);
            if let Some(binding) = binding {
                Source::<BindingTable>::new()
                    .handle(&mut expansion)
                    .define(field, binding);
            }
            FieldBoundForm::new(&mut expansion)
                .lower(field, &Self::bound())
                .unwrap()
        }
    }

    #[test]
    fn a_holder_reaches_a_moved_view_and_an_unmoved_method_without_reading_a_field() {
        let lowered = HolderFixture::lowered("x", Some(Binding::Global("x".to_string())));
        assert_eq!(lowered, Some(Expr::Number(3)));
    }

    #[test]
    fn a_holder_skips_a_field_that_names_no_global() {
        assert_eq!(HolderFixture::lowered("y", None), None);
    }

    #[test]
    fn a_test_reads_state_through_a_source_request() {
        let mut sources = SourceMap::default();
        sources.add(
            "main",
            vec![Form::list(vec![
                Form::symbol("def"),
                Form::symbol("z"),
                Form::Number(5),
            ])],
        );
        let mut expansion = Expansion::new(&mut sources);
        ModuleLoading("main").handle(&mut expansion).unwrap();
        let definitions = Source::<ModuleRegistry>::new()
            .handle(&mut expansion)
            .take_definitions();
        assert_eq!(definitions, vec![("z".to_string(), Expr::Number(5))]);
    }
}
