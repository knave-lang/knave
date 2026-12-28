use super::matched_function::MatchedFunction;
use super::value_site::ValueSite;
use crate::core::BindingArena;
use crate::diagnostic::Diagnostic;
use crate::ownership::copied_reads::ChangedCopy;
use crate::ownership::function_value::FunctionParts;
use crate::ownership::problems::{ChangingFunctionValue, OwnershipProblems};
use crate::source::Span;
use crate::types::{ClosureKind, SpelledApart, SuggestedType, Type, TypeDisplay};

pub(super) struct LostChange<'m> {
    matched: &'m MatchedFunction,
    position: usize,
    changed: ChangedCopy,
    site: ValueSite,
}

impl<'m> LostChange<'m> {
    pub(super) fn new(
        matched: &'m MatchedFunction,
        (position, changed): (usize, ChangedCopy),
        site: ValueSite,
    ) -> Self {
        Self {
            matched,
            position,
            changed,
            site,
        }
    }

    pub(super) fn function(&self) -> &'m FunctionParts {
        self.matched.parts()
    }

    pub(super) fn diagnostic(
        &self,
        span: Span,
        bindings: &BindingArena,
        display: TypeDisplay,
    ) -> Diagnostic {
        let expected_parameters = self.matched.expected().parameters().unwrap_or_default();
        let (expected, found) = SpelledApart::new(display).pair(
            &expected_parameters[self.position],
            &self.function().parameters()[self.position],
        );
        let problem = ChangingFunctionValue {
            function: bindings.get(self.function().binding()).name(),
            param: bindings.get(self.changed.param).name(),
            expected,
            found,
            by_value: SuggestedType::of(&display, &self.with_parameter_by_value()),
        };
        let change = self.changed.change;
        match &self.site {
            ValueSite::Argument => {
                OwnershipProblems::changing_function_argument(span, change, &problem)
            }
            ValueSite::Field(field) => {
                OwnershipProblems::changing_function_field(span, change, &problem, field)
            }
            ValueSite::Local(local) => {
                let name = bindings.get(*local).name();
                OwnershipProblems::changing_function_local(span, change, &problem, name)
            }
        }
    }

    fn with_parameter_by_value(&self) -> Type {
        let mut parameters = self.function().parameters().to_vec();
        parameters[self.position] = parameters[self.position].referent().clone();
        let result = Box::new(self.function().result().clone());
        Type::Function(ClosureKind::Fn, parameters, result)
    }
}
