use crate::core::BindingId;
use crate::ownership::loans::LendingTypes;
use crate::types::{DeclaredTypes, Type, TypedProgram};

#[derive(Clone, Copy)]
pub struct HeldBorrows<'p> {
    program: &'p TypedProgram,
    declared: DeclaredTypes<'p>,
}

impl<'p> HeldBorrows<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            declared: DeclaredTypes::new(program.declarations.types()),
        }
    }

    pub fn exist_in(&self, ty: &Type) -> bool {
        self.program.type_holds_borrow(ty) || self.count(ty) > 0
    }

    pub fn exist_behind(&self, referent: &Type) -> bool {
        self.program.type_holds_borrow(referent) || self.count_behind(referent) > 0
    }

    pub fn all_fit_in(&self, part: &Type, whole: &Type) -> bool {
        self.count(part) >= self.count(whole)
    }

    pub fn all_behind_fit_in(&self, part: &Type, referent: &Type) -> bool {
        self.count(part) >= self.count_behind(referent)
    }

    fn count(&self, ty: &Type) -> usize {
        usize::from(self.declared.is_held_as_view(ty)) + self.count_behind(ty)
    }

    fn count_behind(&self, referent: &Type) -> usize {
        match referent {
            Type::Ref(_, inner) | Type::Mut(_, inner) => 1 + self.count_behind(inner),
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

impl LendingTypes for HeldBorrows<'_> {
    fn include(&self, ty: &Type) -> bool {
        self.exist_in(ty)
    }

    fn include_behind(&self, referent: &Type) -> bool {
        self.exist_behind(referent)
    }

    fn include_apart_from_variables(&self, parameter: &Type) -> bool {
        matches!(parameter, Type::Named(name, _) if self.program.definition_holds_borrow(*name))
    }
}
