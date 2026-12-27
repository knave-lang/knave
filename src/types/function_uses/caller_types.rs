use std::rc::Rc;

use rustc_hash::FxHashMap;

use super::function_uses::FunctionUses;
use super::use_site::UseSite;
use super::use_types::UseTypes;
use crate::core::BindingId;
use crate::types::instantiation_target::InstantiationTarget;
use crate::types::ty::{GenericId, Type};

type Substitution = FxHashMap<GenericId, Type>;

#[derive(Default)]
pub(in crate::types) struct CallerTypes {
    one_types: FxHashMap<BindingId, Substitution>,
    open_literals: FxHashMap<GenericId, Rc<[Type]>>,
}

impl CallerTypes {
    pub(in crate::types) fn into_one_types(self) -> FxHashMap<BindingId, Substitution> {
        self.one_types
    }

    pub(in crate::types) fn use_at(
        &self,
        site: &UseSite,
        target: &InstantiationTarget,
    ) -> UseTypes {
        let own = match self.one_types.get(&site.enclosing) {
            Some(caller) => target.types_given(&site.actual.substitute(caller)),
            None => target.types_given(&site.actual),
        };
        own.traced_through_caller(target.literals(), |passed| self.open_types_of(passed))
    }

    fn open_types_of(&self, passed: &Type) -> Option<Rc<[Type]>> {
        let Type::Generic(generic) = passed else {
            return None;
        };
        self.open_literals.get(generic).cloned()
    }

    pub(in crate::types) fn record(
        &mut self,
        group: &[(BindingId, &FunctionUses)],
        agreed: &Substitution,
    ) {
        for (member, entry) in group {
            for literal in entry.target().literals().iter() {
                if !agreed.contains_key(&literal) {
                    let passed = Self::passed_types(group, literal);
                    self.open_literals.insert(literal, passed.into());
                }
            }
            if !agreed.is_empty() {
                self.one_types.insert(*member, agreed.clone());
            }
        }
    }

    fn passed_types(group: &[(BindingId, &FunctionUses)], literal: GenericId) -> Vec<Type> {
        let mut passed = Vec::new();
        let unknown = [Type::Generic(literal)];
        for (_, entry) in group {
            for (_, used) in entry.uses_of(literal) {
                for ty in used.traced(literal).unwrap_or(&unknown) {
                    if !passed.contains(ty) {
                        passed.push(ty.clone());
                    }
                }
            }
        }
        passed
    }
}
