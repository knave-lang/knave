use super::{
    ContainerView, EmittedGenerics, EmittedResult, Implementations, PassedType, TypeShape,
};
use crate::core::{AutoborrowedReceiver, ParsedTemplate, TextOrigin};
use crate::types::borrowed_index::BorrowedIndex;
use crate::types::clause_choice::ClauseChoice;
use crate::types::ty::Type;
use crate::types::typed::{TypedDefinition, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram};

#[derive(Clone, Copy)]
pub(super) struct EmittedCalls<'p> {
    program: &'p TypedProgram,
    implementations: &'p Implementations<'p>,
}

impl<'p> EmittedCalls<'p> {
    pub(super) fn new(program: &'p TypedProgram, implementations: &'p Implementations<'p>) -> Self {
        Self {
            program,
            implementations,
        }
    }

    pub(super) fn called(&self, callee: &TypedExpr, passed: &[PassedType]) -> Type {
        let called = match self.called_definition(callee) {
            Some(definition) => Self::called_as_declared(definition, &callee.ty, passed),
            None => Self::called_as_checked(&callee.ty, passed),
        };
        self.with_a_shown_result(callee, called)
    }

    pub(super) fn held_as_a_value(&self, function: &TypedExpr) -> Type {
        self.with_a_shown_result(function, function.ty.clone())
    }

    pub(super) fn fills_a_program_template(&self, function: &TypedExpr) -> bool {
        let definition = self.called_definition(function);
        let written = definition.map_or(function, |definition| &definition.value);
        matches!(
            &written.kind,
            TypedExprKind::Leaf(TypedLeaf::Rust(template)) if template.origin == TextOrigin::Written
        )
    }

    fn with_a_shown_result(&self, function: &TypedExpr, called: Type) -> Type {
        if self.fills_a_program_template(function) {
            EmittedResult::without_references(called)
        } else {
            called
        }
    }

    pub(super) fn indexes_in_place(&self, callee: &TypedExpr) -> bool {
        self.reads_template(callee, |template| {
            BorrowedIndex::place(template.text()).is_some()
        })
    }

    pub(super) fn reads_a_member_of(&self, argument: usize, callee: &TypedExpr) -> bool {
        self.reads_template(callee, |template| {
            AutoborrowedReceiver::of(template).is(argument)
        })
    }

    fn reads_template(&self, callee: &TypedExpr, reads: impl Fn(&ParsedTemplate) -> bool) -> bool {
        ClauseChoice::new(self.program).read_selected_template(callee, false, reads)
    }

    fn called_definition(&self, callee: &TypedExpr) -> Option<&'p TypedDefinition> {
        match &callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(binding)) => {
                self.implementations.definition(*binding)
            }
            _ => None,
        }
    }

    fn called_as_declared(
        definition: &TypedDefinition,
        checked: &Type,
        passed: &[PassedType],
    ) -> Type {
        let declared = &definition.scheme.body;
        let parameters = declared.parameters().unwrap_or_default().iter();
        let passed = parameters
            .zip(passed)
            .filter_map(|(parameter, passed)| Some((parameter, passed.emitted()?)));
        EmittedGenerics::filled_in(declared, checked, passed)
    }

    pub(super) fn called_as_checked(checked: &Type, passed: &[PassedType]) -> Type {
        let Type::Function(kind, parameters, result) = checked else {
            return checked.clone();
        };
        let emitted: Vec<Type> = parameters
            .iter()
            .zip(passed)
            .map(|(parameter, passed)| passed.emitted().unwrap_or(parameter))
            .map(Type::without_written_lifetimes)
            .collect();
        let mut pairs = parameters.iter().zip(&emitted);
        let is_as_checked = pairs.all(|(parameter, emitted)| {
            let parameter = parameter.without_written_lifetimes();
            ContainerView::new(emitted, &parameter).keeps_every_part()
        });
        let result = if is_as_checked {
            result.as_ref().clone()
        } else {
            TypeShape::of(result).without_references()
        };
        Type::Function(*kind, emitted, Box::new(result))
    }
}

#[cfg(test)]
mod tests {
    use super::{EmittedCalls, Implementations, PassedType};
    use crate::types::ClosureKind;
    use crate::types::ty::Type;
    use crate::types::typed_program_fixture::TypedProgramFixture;

    struct CallFixture;

    impl CallFixture {
        fn of(parameter: Type, result: Type) -> Type {
            Type::Function(ClosureKind::Fn, vec![parameter], Box::new(result))
        }

        fn fills_a_program_template(name: &str, source: &str) -> bool {
            let typed = TypedProgramFixture::new(source);
            let implementations = Implementations::new(typed.program());
            let calls = EmittedCalls::new(typed.program(), &implementations);
            calls.fills_a_program_template(typed.definition_value(name))
        }
    }

    #[test]
    fn a_call_with_the_checked_types_keeps_the_checked_result() {
        let lent = Type::shared(Type::unit());
        let checked = CallFixture::of(lent.clone(), lent.clone());
        assert_eq!(
            EmittedCalls::called_as_checked(&checked, &[PassedType::Emitted(lent)]),
            checked
        );
        assert_eq!(
            EmittedCalls::called_as_checked(&checked, &[PassedType::OfUnfinishedNeed(0)]),
            checked
        );
    }

    #[test]
    fn a_call_with_another_type_loses_the_references_of_its_result() {
        let (unit, lent) = (Type::unit(), Type::shared(Type::unit()));
        let checked = CallFixture::of(unit.clone(), lent.clone());
        let called =
            EmittedCalls::called_as_checked(&checked, &[PassedType::Emitted(lent.clone())]);
        assert_eq!(called, CallFixture::of(lent, unit));
    }

    #[test]
    fn a_template_is_the_programs_unless_the_prelude_writes_it() {
        let template = r#"(rust "vec![{0}]" (where (a) (fn (a) (vec a))))"#;
        let written = format!("(def kept {template})");
        let expanded = format!("(defrule expanded (() {template})) (def kept (expanded))");
        assert!(CallFixture::fills_a_program_template("kept", &written));
        assert!(CallFixture::fills_a_program_template("kept", &expanded));
        assert!(!CallFixture::fills_a_program_template(
            "clone",
            "(defn main () (println (clone 1)))"
        ));
    }

    #[test]
    fn a_function_fills_no_template() {
        let source = "(defn kept (x) x)";
        assert!(!CallFixture::fills_a_program_template("kept", source));
    }

    #[test]
    fn a_callee_that_is_no_function_keeps_its_type() {
        let unit = Type::unit();
        assert_eq!(EmittedCalls::called_as_checked(&unit, &[]), unit);
    }
}
