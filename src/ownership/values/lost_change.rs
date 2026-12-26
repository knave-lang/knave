use super::value_site::ValueSite;
use crate::core::BindingArena;
use crate::diagnostic::Diagnostic;
use crate::ownership::copied_reads::ChangedCopy;
use crate::ownership::function_value::FunctionParts;
use crate::ownership::problems::{ChangingFunctionValue, OwnershipProblems};
use crate::source::Span;
use crate::types::{ClosureKind, SpelledApart, Type, TypeDisplay, TypePaster};

pub(super) struct LostChange<'t> {
    pub(super) function: &'t FunctionParts,
    pub(super) expected_parameters: &'t [Type],
    pub(super) position: usize,
    pub(super) changed: ChangedCopy,
    pub(super) site: ValueSite,
}

impl LostChange<'_> {
    pub(super) fn diagnostic(
        &self,
        span: Span,
        bindings: &BindingArena,
        display: TypeDisplay,
    ) -> Diagnostic {
        let (expected, found) = SpelledApart::new(display).pair(
            &self.expected_parameters[self.position],
            &self.function.parameters[self.position],
        );
        let problem = ChangingFunctionValue {
            function: bindings.get(self.function.binding).name(),
            param: bindings.get(self.changed.param).name(),
            expected,
            found,
            by_value: TypePaster::paste(&display, &self.with_parameter_by_value()),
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
        let mut parameters = self.function.parameters.clone();
        parameters[self.position] = parameters[self.position].referent().clone();
        let result = Box::new(self.function.result.clone());
        Type::Function(ClosureKind::Fn, parameters, result)
    }
}
