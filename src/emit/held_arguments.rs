use rustc_hash::FxHashMap;

use super::closure_hold::ClosureHold;
use super::held_closures::HeldClosures;
use crate::types::{DeclaredParts, GenericId, Type};

#[derive(Default)]
pub(super) struct HeldArguments {
    bound: FxHashMap<GenericId, HeldClosures>,
}

impl HeldArguments {
    pub(super) fn parts_of(
        declared: &DeclaredParts<'_>,
        holder: &HeldClosures,
    ) -> Vec<HeldClosures> {
        let arguments = Self {
            bound: declared.arguments(holder.parts()),
        };
        (declared.types().iter())
            .map(|part| arguments.reaching(part))
            .collect()
    }

    pub(super) fn bind(&mut self, declared: &Type, held: &HeldClosures) {
        match declared {
            Type::Generic(generic) => self.join(*generic, held),
            Type::Ref(_, inner) | Type::Mut(_, inner) => self.bind(inner, held.referent()),
            Type::Named(_, parts) => {
                for (declared, held) in parts.iter().zip(held.parts()) {
                    self.bind(declared, held);
                }
            }
            Type::Function(..) | Type::Var(_) | Type::Primitive(_) | Type::TraitObject(_) => {}
        }
    }

    pub(super) fn reaching(&self, declared: &Type) -> HeldClosures {
        match declared {
            Type::Generic(generic) => {
                (self.bound.get(generic).cloned()).unwrap_or(HeldClosures::None)
            }
            Type::Named(_, parts) => {
                HeldClosures::Parts(parts.iter().map(|part| self.reaching(part)).collect())
            }
            Type::Ref(_, inner) | Type::Mut(_, inner) => {
                HeldClosures::Borrowed(Box::new(self.reaching(inner)))
            }
            Type::Function(..) | Type::Var(_) | Type::Primitive(_) | Type::TraitObject(_) => {
                HeldClosures::all(declared, ClosureHold::Unknown)
            }
        }
    }

    fn join(&mut self, generic: GenericId, held: &HeldClosures) {
        let known = self.bound.entry(generic).or_insert(HeldClosures::None);
        *known = known.joined(held);
    }
}
