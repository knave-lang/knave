use rustc_hash::FxHashSet;

use crate::types::{GenericId, Lifetime, Type, TypedProgram};

#[derive(Default)]
pub struct BorrowNames {
    lifetimes: FxHashSet<Lifetime>,
    generics: FxHashSet<GenericId>,
}

impl BorrowNames {
    pub fn of(program: &TypedProgram, ty: &Type) -> Self {
        let mut names = Self::default();
        names.collect(program, ty);
        names
    }

    pub fn share_a_lifetime(&self, other: &Self) -> bool {
        !self.lifetimes.is_disjoint(&other.lifetimes)
    }

    pub fn share_a_generic(&self, other: &Self) -> bool {
        !self.generics.is_disjoint(&other.generics)
    }

    fn collect(&mut self, program: &TypedProgram, ty: &Type) {
        self.lifetimes.extend(ty.reference_lifetime());
        match ty {
            Type::Generic(generic) => {
                self.generics.insert(*generic);
            }
            Type::Named(binding, _) if program.has_lifetime_parameter(*binding) => {
                self.lifetimes.insert(Lifetime::Elided);
            }
            _ => {}
        }
        for part in ty.parts() {
            self.collect(program, part);
        }
    }
}
