use std::rc::Rc;

use rustc_hash::FxHashMap;

use super::function_uses::{FunctionUses, UseSite, UseTypes};
use super::ty::{GenericId, Type};
use crate::core::BindingId;

type Substitution = FxHashMap<GenericId, Type>;

#[derive(Default)]
pub(super) struct CallerTypes {
    one_types: FxHashMap<BindingId, Substitution>,
    open_literals: FxHashMap<GenericId, Rc<[Type]>>,
}

impl CallerTypes {
    pub(super) fn into_one_types(self) -> FxHashMap<BindingId, Substitution> {
        self.one_types
    }

    pub(super) fn use_at(&self, site: &UseSite, entry: &FunctionUses) -> UseTypes {
        let own = match self.one_types.get(&site.enclosing) {
            Some(caller) => entry.types_given(&site.actual.substitute(caller), site.kind),
            None => entry.types_given(&site.actual, site.kind),
        };
        let through_caller = (entry.params.iter().zip(&own.types).enumerate())
            .filter(|(_, (param, _))| entry.is_literal(**param))
            .filter_map(|(index, (_, ty))| Some((index, self.open_types_of(ty.as_ref()?)?)))
            .collect();
        UseTypes {
            through_caller,
            ..own
        }
    }

    fn open_types_of(&self, passed: &Type) -> Option<Rc<[Type]>> {
        let Type::Generic(generic) = passed else {
            return None;
        };
        self.open_literals.get(generic).cloned()
    }

    pub(super) fn record(&mut self, group: &[(BindingId, &FunctionUses)], agreed: &Substitution) {
        for (member, entry) in group {
            for (literal, _) in &entry.literal {
                if !agreed.contains_key(literal) {
                    let passed = Self::passed_types(group, *literal);
                    self.open_literals.insert(*literal, passed.into());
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
            let Some(index) = entry.index_of(literal) else {
                continue;
            };
            for used in &entry.uses {
                for ty in used.traced(index).unwrap_or(&unknown) {
                    if !passed.contains(ty) {
                        passed.push(ty.clone());
                    }
                }
            }
        }
        passed
    }
}
