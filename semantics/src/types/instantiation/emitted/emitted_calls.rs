use super::{EmittedGenerics, EmittedResult, LambdaParameters};
use crate::core::{AutoborrowedReceiver, ParsedTemplate};
use crate::types::instantiation::{
    CalledTemplates, ContainerView, Implementations, PassedType, TypeShape,
};
use crate::types::templates::ClauseChoice;
use crate::types::ty::Type;
use crate::types::typed::{
    BorrowedIndex, TypedDefinition, TypedExpr, TypedExprKind, TypedLambda, TypedLeaf, TypedProgram,
};

#[derive(Clone, Copy)]
pub(in crate::types::instantiation) struct EmittedCalls<'p> {
    program: &'p TypedProgram,
    implementations: &'p Implementations<'p>,
}

impl<'p> EmittedCalls<'p> {
    pub(in crate::types::instantiation) fn new(
        program: &'p TypedProgram,
        implementations: &'p Implementations<'p>,
    ) -> Self {
        Self {
            program,
            implementations,
        }
    }

    pub(in crate::types::instantiation) fn called(
        &self,
        callee: &TypedExpr,
        passed: &[PassedType],
    ) -> Type {
        let called = match self.called_definition(callee) {
            Some(definition) => Self::called_as_declared(definition, &callee.ty, passed),
            None => Self::called_as_checked(&callee.ty, passed),
        };
        self.with_a_shown_result(callee, called)
    }

    pub(in crate::types::instantiation) fn held(&self, function: &TypedExpr) -> Type {
        let held = match self.called_definition(function) {
            Some(definition) => Self::called_as_declared(definition, &function.ty, &[]),
            None => TypeShape::of(&function.ty).without_references(),
        };
        self.with_a_shown_result(function, held)
    }

    fn with_a_shown_result(&self, function: &TypedExpr, called: Type) -> Type {
        if CalledTemplates::new(self.program, self.implementations)
            .fills_a_program_template(function)
        {
            EmittedResult::without_references(called)
        } else {
            called
        }
    }

    pub(in crate::types::instantiation) fn lambda_parameters(
        &self,
        lambda: &TypedLambda,
    ) -> Vec<Type> {
        LambdaParameters::new(self.program).emitted(lambda)
    }

    pub(in crate::types::instantiation) fn indexes_in_place(&self, callee: &TypedExpr) -> bool {
        self.reads_template(callee, |template| {
            BorrowedIndex::place(template.text()).is_some()
        })
    }

    pub(in crate::types::instantiation) fn reads_a_member_of(
        &self,
        argument: usize,
        callee: &TypedExpr,
    ) -> bool {
        self.reads_template(callee, |template| {
            AutoborrowedReceiver::of(template).is(argument)
        })
    }

    fn reads_template(&self, callee: &TypedExpr, reads: impl Fn(&ParsedTemplate) -> bool) -> bool {
        ClauseChoice::new(self.program).read_selected_template(callee, false, reads)
    }

    fn called_definition(&self, callee: &TypedExpr) -> Option<&'p TypedDefinition> {
        match &callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(binding, _)) => {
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
        let (functions, values): (Vec<_>, Vec<_>) =
            passed.partition(|(parameter, _)| matches!(parameter, Type::Function(..)));
        EmittedGenerics::filled_in(declared, checked, values.into_iter().chain(functions))
    }

    pub(in crate::types::instantiation) fn called_as_checked(
        checked: &Type,
        passed: &[PassedType],
    ) -> Type {
        let Type::Function(kind, parameters, result) = checked else {
            return checked.clone();
        };
        let emitted: Vec<Type> = passed
            .iter()
            .map(|passed| passed.emitted_or_held().without_written_lifetimes())
            .collect();
        let is_shown = passed.iter().all(|passed| passed.emitted().is_some());
        let mut pairs = parameters.iter().zip(&emitted);
        let is_as_checked = pairs.all(|(parameter, emitted)| {
            let parameter = parameter.without_written_lifetimes();
            ContainerView::new(emitted, &parameter).keeps_every_part()
        });
        let result = if is_shown && is_as_checked {
            result.as_ref().clone()
        } else {
            TypeShape::of(result).without_references()
        };
        Type::Function(*kind, emitted, Box::new(result))
    }
}

#[cfg(test)]
mod tests {
    use super::{EmittedCalls, EmittedResult, Implementations, PassedType};
    use crate::core::BindingId;
    use crate::source::{SourceId, Span};
    use crate::typed_fixtures::TypedProgramFixture;
    use crate::types::ClosureKind;
    use crate::types::ty::Type;
    use crate::types::typed::{TypedExpr, TypedExprKind, TypedLeaf};

    struct CallFixture;

    impl CallFixture {
        fn of(parameter: Type, result: Type) -> Type {
            Type::Function(ClosureKind::Fn, vec![parameter], Box::new(result))
        }
    }

    #[test]
    fn a_call_keeps_the_checked_result_only_if_each_argument_is_shown_to_have_its_checked_type() {
        let (unit, lent) = (Type::unit(), Type::shared(Type::unit()));
        let checked = CallFixture::of(lent.clone(), lent.clone());
        let named = PassedType::OfUnfinishedNeed {
            need: Some(0),
            held: lent.clone(),
        };
        assert_eq!(
            EmittedCalls::called_as_checked(&checked, &[PassedType::Emitted(lent.clone())]),
            checked
        );
        assert_eq!(
            EmittedCalls::called_as_checked(&checked, &[named]),
            CallFixture::of(lent, unit)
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
    fn a_held_function_without_a_definition_shows_no_reference() {
        let typed = TypedProgramFixture::new("(defn main () (println 1))");
        let implementations = Implementations::new(typed.program());
        let calls = EmittedCalls::new(typed.program(), &implementations);
        let (unit, lent) = (Type::unit(), Type::shared(Type::unit()));
        let held = calls.held(&TypedExpr {
            kind: TypedExprKind::Leaf(TypedLeaf::Local(BindingId::from_index(0))),
            ty: CallFixture::of(lent.clone(), lent),
            span: Span::new(SourceId::new(0), 0..0),
        });
        assert_eq!(held, CallFixture::of(unit.clone(), unit));
    }

    #[test]
    fn a_held_program_template_returns_no_reference() {
        let typed = TypedProgramFixture::new(
            r#"(def kept (rust "{0}" (where (a) (fn ((ref a)) (ref a)))))
               (defn caller () (local held kept) (println (held (ref 1))))"#,
        );
        let implementations = Implementations::new(typed.program());
        let calls = EmittedCalls::new(typed.program(), &implementations);
        let held = calls.held(typed.last_let_value("caller"));
        assert!(!EmittedResult::of_call(held).is_reference());
    }

    #[test]
    fn a_value_tells_a_generic_before_a_function_does() {
        let typed = TypedProgramFixture::new("(defn apply-to (action value) (action value))");
        let mut definitions = typed.program().modules.iter().flat_map(|m| &m.definitions);
        let applied = definitions
            .find(|definition| {
                typed.program().bindings.get(definition.binding).name() == "apply-to"
            })
            .expect("the source defines the function");
        let (unit, lent) = (Type::unit(), Type::shared(Type::unit()));
        let action = CallFixture::of(unit.clone(), unit.clone());
        let checked = Type::Function(
            ClosureKind::Fn,
            vec![CallFixture::of(lent.clone(), unit.clone()), lent.clone()],
            Box::new(unit),
        );
        let passed = [action, lent.clone()].map(PassedType::Emitted);
        let called = EmittedCalls::called_as_declared(applied, &checked, &passed);
        assert_eq!(called.parameters().expect("a function")[1], lent);
    }

    #[test]
    fn a_callee_that_is_no_function_keeps_its_type() {
        let unit = Type::unit();
        assert_eq!(EmittedCalls::called_as_checked(&unit, &[]), unit);
    }
}
