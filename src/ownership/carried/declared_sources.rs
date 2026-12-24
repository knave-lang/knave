use super::carried_sources::CarriedSources;
use super::carried_type::CarriedType;
use super::hidden_lifetimes::HiddenLifetimes;
use crate::core::BindingId;
use crate::types::{Lifetime, Type, TypedProgram};

pub struct DeclaredSources<'p> {
    program: &'p TypedProgram,
    sources: CarriedSources,
}

impl<'p> DeclaredSources<'p> {
    pub fn of(program: &'p TypedProgram, declared: &Type, carried: &CarriedType) -> CarriedSources {
        let mut search = Self {
            program,
            sources: CarriedSources::default(),
        };
        search.add(declared, carried);
        search.sources
    }

    fn add(&mut self, declared: &Type, carried: &CarriedType) {
        if carried.is_free() {
            return;
        }
        match declared {
            Type::Primitive(_) => {}
            Type::Generic(generic) => self.sources.add_generic(*generic, carried),
            Type::Ref(lifetime, place) | Type::Mut(lifetime, place) => {
                self.sources.lifetimes.insert(*lifetime);
                self.add(place, &carried.clone().dereferenced());
            }
            Type::Named(binding, arguments) => self.add_named(*binding, arguments, carried),
            Type::Function(..) | Type::TraitObject(_) | Type::Var(_) => {
                self.sources.lifetimes.insert(Lifetime::Elided);
                self.sources.add_mentioned(declared);
            }
        }
    }

    fn add_named(&mut self, binding: BindingId, arguments: &[Type], carried: &CarriedType) {
        let parts = carried.parts_of(binding);
        let carries_a_hidden_lifetime = match parts {
            Some(parts) => !parts.lifetimes.is_empty(),
            None => HiddenLifetimes::new(self.program).may_be_in(binding),
        };
        if carries_a_hidden_lifetime {
            self.sources.lifetimes.insert(Lifetime::Elided);
        }
        match (parts, arguments) {
            (Some(parts), _) => (arguments.iter().zip(&parts.arguments))
                .for_each(|(argument, part)| self.add(argument, part)),
            (None, [item]) => self.add(item, carried.sole_argument()),
            (None, _) => {
                (arguments.iter()).for_each(|argument| self.add(argument, &CarriedType::Whole))
            }
        }
    }
}
