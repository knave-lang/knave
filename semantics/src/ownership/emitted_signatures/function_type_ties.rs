use crate::types::{Lifetime, Type, TypeLifetimes, TypedProgram};

pub(super) struct FunctionTypeTies<'p, 't> {
    program: &'p TypedProgram,
    function: &'t Type,
}

impl<'p, 't> FunctionTypeTies<'p, 't> {
    pub(super) fn new(program: &'p TypedProgram, function: &'t Type) -> Self {
        Self { program, function }
    }

    pub(super) fn tie(&self, position: usize) -> bool {
        let (parameters, result) = (self.function.parameters(), self.function.function_result());
        (parameters.and_then(|parameters| parameters.get(position)))
            .zip(result)
            .is_some_and(|(parameter, result)| {
                self.elide_one_lifetime(parameter, result)
                    || Self::write_one_lifetime(parameter, result)
            })
    }

    fn elide_one_lifetime(&self, parameter: &Type, result: &Type) -> bool {
        [parameter, result]
            .iter()
            .all(|ty| self.program.borrow_lifetimes(ty) > 0)
    }

    fn write_one_lifetime(parameter: &Type, result: &Type) -> bool {
        let kept = TypeLifetimes::of(result).all();
        (TypeLifetimes::of(parameter).all().iter())
            .any(|lifetime| *lifetime != Lifetime::Elided && kept.contains(lifetime))
    }
}
