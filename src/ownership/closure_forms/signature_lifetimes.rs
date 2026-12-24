use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::types::{Lifetime, MentionedGenerics, Type, TypedProgram};

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum EmittedLifetime {
    Written(BindingId),
    Shared,
    Own,
}

pub(super) struct SignatureLifetimes<'p> {
    program: &'p TypedProgram,
    parameters: &'p [Type],
    result: &'p Type,
    sharing: SharingPositions,
}

pub(super) struct SharingPositions {
    whole: FxHashSet<usize>,
    beneath_a_reference: FxHashSet<usize>,
}

impl SharingPositions {
    pub(super) fn whole(positions: FxHashSet<usize>) -> Self {
        Self {
            whole: positions,
            beneath_a_reference: FxHashSet::default(),
        }
    }

    pub(super) fn leaving_the_outer_reference_of(self, positions: FxHashSet<usize>) -> Self {
        Self {
            whole: &self.whole - &positions,
            beneath_a_reference: positions,
        }
    }

    fn contain(&self, position: usize) -> bool {
        self.whole.contains(&position) || self.beneath_a_reference.contains(&position)
    }
}

impl<'p> SignatureLifetimes<'p> {
    pub(super) fn new(
        program: &'p TypedProgram,
        (parameters, result): (&'p [Type], &'p Type),
        sharing: SharingPositions,
    ) -> Self {
        Self {
            program,
            parameters,
            result,
            sharing,
        }
    }

    pub(super) fn lenders(&self) -> Vec<usize> {
        let returned = self.returned();
        (self.parameters.iter().enumerate())
            .filter(|(position, parameter)| {
                (self.of_part(*position, parameter).iter())
                    .any(|lifetime| returned.contains(lifetime))
            })
            .map(|(position, _)| position)
            .collect()
    }

    pub(super) fn lend_all_of(&self, position: usize, part: &Type) -> bool {
        let returned = self.returned();
        !self.sharing.beneath_a_reference.contains(&position)
            && (self.of_part(position, part).iter()).all(|lifetime| returned.contains(lifetime))
    }

    pub(super) fn leave_a_borrow_untied(&self) -> bool {
        let taken: FxHashSet<EmittedLifetime> = (self.parameters.iter().enumerate())
            .flat_map(|(position, parameter)| self.of_part(position, parameter))
            .collect();
        !self.returned().is_subset(&taken)
    }

    pub(super) fn give_the_result_one(&self) -> bool {
        self.returned().len() == 1 && MentionedGenerics::of(self.result).into_ids().is_empty()
    }

    fn returned(&self) -> FxHashSet<EmittedLifetime> {
        let elided = self.elided_in_the_result();
        (self.in_type(self.result).into_iter())
            .map(|lifetime| Self::emitted(lifetime, elided))
            .collect()
    }

    fn elided_in_the_result(&self) -> EmittedLifetime {
        let taken: FxHashSet<Lifetime> = (self.parameters.iter())
            .flat_map(|parameter| self.in_type(parameter))
            .collect();
        let mut distinct = taken.into_iter();
        match (distinct.next(), distinct.next()) {
            (Some(only), None) => Self::emitted(only, EmittedLifetime::Shared),
            _ => EmittedLifetime::Shared,
        }
    }

    fn of_part(&self, position: usize, part: &Type) -> Vec<EmittedLifetime> {
        let elided = if self.sharing.contain(position) {
            EmittedLifetime::Shared
        } else {
            EmittedLifetime::Own
        };
        (self.in_type(part).into_iter())
            .map(|lifetime| Self::emitted(lifetime, elided))
            .collect()
    }

    fn emitted(lifetime: Lifetime, elided: EmittedLifetime) -> EmittedLifetime {
        match lifetime {
            Lifetime::Written(binding) => EmittedLifetime::Written(binding),
            Lifetime::Elided => elided,
        }
    }

    fn in_type(&self, ty: &Type) -> Vec<Lifetime> {
        let own = match ty {
            Type::Ref(lifetime, _) | Type::Mut(lifetime, _) => Some(*lifetime),
            Type::Named(named, _) => {
                (self.program.has_lifetime_parameter(*named)).then_some(Lifetime::Elided)
            }
            Type::Function(..) => {
                let outer = self.program.type_holds_borrow(ty);
                return outer.then_some(Lifetime::Elided).into_iter().collect();
            }
            _ => None,
        };
        let in_parts = ty.parts().into_iter().flat_map(|part| self.in_type(part));
        own.into_iter().chain(in_parts).collect()
    }
}
