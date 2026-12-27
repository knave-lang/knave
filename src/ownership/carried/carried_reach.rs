use rustc_hash::FxHashSet;

use super::carried_sources::CarriedSources;
use super::carried_type::{CarriedParts, CarriedType};
use super::hidden_lifetimes::HiddenLifetimes;
use crate::core::BindingId;
use crate::types::owners::IteratorDrop;
use crate::types::{Lifetime, Type, TypedProgram};

#[derive(Clone, Copy, PartialEq, Eq)]
enum UnnamedSources {
    Present,
    Absent,
}

impl UnnamedSources {
    fn of(sources: &CarriedSources) -> Self {
        if sources.captures.hold_the_borrow()
            || !sources.generics.is_empty()
            || sources.lifetimes.contains(&Lifetime::Elided)
        {
            Self::Present
        } else {
            Self::Absent
        }
    }
}

pub struct CarriedReach<'p> {
    program: &'p TypedProgram,
    sources: CarriedSources,
    unnamed: UnnamedSources,
}

impl<'p> CarriedReach<'p> {
    pub fn of(program: &'p TypedProgram, sources: CarriedSources) -> Self {
        if sources.lifetimes.is_empty() {
            Self::without_unnamed_lifetimes(program, sources)
        } else {
            Self::with_unnamed_lifetimes(program, sources)
        }
    }

    pub fn with_unnamed_lifetimes(program: &'p TypedProgram, mut sources: CarriedSources) -> Self {
        let unnamed = UnnamedSources::of(&sources);
        sources.lifetimes.insert(Lifetime::Elided);
        Self {
            program,
            sources,
            unnamed,
        }
    }

    pub fn without_unnamed_lifetimes(
        program: &'p TypedProgram,
        mut sources: CarriedSources,
    ) -> Self {
        let unnamed = UnnamedSources::of(&sources);
        sources.lifetimes.remove(&Lifetime::Elided);
        Self {
            program,
            sources,
            unnamed,
        }
    }

    pub fn carried_by(&self, declared: &Type) -> CarriedType {
        match declared {
            Type::Primitive(_) => CarriedType::Free,
            Type::Generic(generic) => self.sources.generic(*generic),
            Type::Ref(lifetime, place) | Type::Mut(lifetime, place) => {
                self.carried_reference(*lifetime, self.carried_by(place))
            }
            Type::Named(binding, arguments) => CarriedParts {
                binding: *binding,
                lifetimes: self.hidden_lifetimes(*binding),
                arguments: arguments.iter().map(|part| self.carried_by(part)).collect(),
                iterators: self.drop_of_iterators(*binding),
            }
            .carried(),
            Type::Function(..) | Type::TraitObject(_) | Type::Var(_) => CarriedType::Whole,
        }
    }

    fn carried_reference(&self, lifetime: Lifetime, place: CarriedType) -> CarriedType {
        if self.sources.lifetimes.contains(&lifetime) || !place.is_free() {
            place.borrowed()
        } else {
            CarriedType::Free
        }
    }

    fn drop_of_iterators(&self, binding: BindingId) -> IteratorDrop {
        if HiddenLifetimes::new(self.program).are_captured_by(binding) {
            IteratorDrop::Unknown
        } else {
            IteratorDrop::Plain
        }
    }

    fn hidden_lifetimes(&self, binding: BindingId) -> FxHashSet<Lifetime> {
        let hidden = HiddenLifetimes::new(self.program);
        let is_captured =
            self.unnamed == UnnamedSources::Present && hidden.are_captured_by(binding);
        let is_named =
            self.sources.lifetimes.contains(&Lifetime::Elided) && hidden.are_declared_by(binding);
        (is_captured || is_named)
            .then_some(Lifetime::Elided)
            .into_iter()
            .collect()
    }
}
