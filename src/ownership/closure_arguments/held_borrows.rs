use crate::core::BindingId;
use crate::types::{Type, TypedProgram};

#[derive(Clone, Copy)]
pub struct HeldBorrows<'p> {
    program: &'p TypedProgram,
}

impl<'p> HeldBorrows<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self { program }
    }

    pub fn all_fit_in(&self, part: &Type, whole: &Type) -> bool {
        self.count(part) >= self.count(whole)
    }

    fn count(&self, ty: &Type) -> usize {
        match ty {
            Type::Ref(_, inner) | Type::Mut(_, inner) => 1 + self.count(inner),
            Type::Named(binding, arguments) => {
                let in_arguments: usize =
                    arguments.iter().map(|argument| self.count(argument)).sum();
                self.lifetime_parameters(*binding) + in_arguments
            }
            _ => 0,
        }
    }

    fn lifetime_parameters(&self, binding: BindingId) -> usize {
        let types = self.program.declarations.types();
        let written = (types.structs().get(binding).map(|found| &found.lifetimes))
            .or_else(|| types.enums().get(binding).map(|found| &found.lifetimes))
            .map_or(0, Vec::len);
        written.max(usize::from(self.program.has_lifetime_parameter(binding)))
    }
}
