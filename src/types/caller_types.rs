use std::rc::Rc;

use rustc_hash::{FxHashMap, FxHashSet};

use super::function_uses::{FunctionUses, SiteUses, UseSite, UseTypes};
use super::ty::{GenericId, Type};
use crate::core::BindingId;

type Substitution = FxHashMap<GenericId, Type>;

#[derive(Default)]
pub(super) struct CallerTypes {
    one_types: FxHashMap<BindingId, Substitution>,
    open_literals: FxHashMap<BindingId, Rc<[Substitution]>>,
    uncalled_literals: FxHashSet<GenericId>,
}

impl CallerTypes {
    pub(super) fn into_one_types(self) -> FxHashMap<BindingId, Substitution> {
        self.one_types
    }

    pub(super) fn is_uncalled_literal(&self, ty: &Type) -> bool {
        matches!(ty, Type::Generic(generic) if self.uncalled_literals.contains(generic))
    }

    pub(super) fn uses_at(&self, site: &UseSite, entry: &FunctionUses) -> SiteUses {
        match self.one_types.get(&site.enclosing) {
            Some(caller) => self.traced(&site.actual.substitute(caller), site, entry),
            None => self.traced(&site.actual, site, entry),
        }
    }

    fn traced(&self, actual: &Type, site: &UseSite, entry: &FunctionUses) -> SiteUses {
        let own = entry.types_given(actual, site.kind);
        let mut through_caller: Vec<UseTypes> = Vec::new();
        if Self::passes_undecided_literal(&own, entry) {
            for caller in self.open_literals_of(site.enclosing) {
                let traced = entry.types_given(&actual.substitute(caller), site.kind);
                if !through_caller.contains(&traced) {
                    through_caller.push(traced);
                }
            }
        }
        SiteUses {
            own,
            through_caller,
        }
    }

    fn passes_undecided_literal(own: &UseTypes, entry: &FunctionUses) -> bool {
        (entry.params.iter().zip(&own.types))
            .any(|(param, ty)| entry.is_literal(*param) && matches!(ty, Some(Type::Generic(_))))
    }

    fn open_literals_of(&self, caller: BindingId) -> &[Substitution] {
        self.open_literals.get(&caller).map_or(&[], Rc::as_ref)
    }

    pub(super) fn record(&mut self, group: &[(BindingId, &FunctionUses)], agreed: Substitution) {
        let open: FxHashSet<GenericId> = (group.iter().flat_map(|(_, entry)| &entry.literal))
            .map(|(literal, _)| *literal)
            .filter(|literal| !agreed.contains_key(literal))
            .collect();
        if !open.is_empty() {
            self.record_open(group, open);
        }
        if !agreed.is_empty() {
            for (member, _) in group {
                self.one_types.insert(*member, agreed.clone());
            }
        }
    }

    fn record_open(&mut self, group: &[(BindingId, &FunctionUses)], open: FxHashSet<GenericId>) {
        let passed = Self::passed_literals(group, &open);
        if passed.is_empty() {
            self.uncalled_literals.extend(open);
            return;
        }
        let passed: Rc<[Substitution]> = passed.into();
        for (member, _) in group {
            self.open_literals.insert(*member, Rc::clone(&passed));
        }
    }

    fn passed_literals(
        group: &[(BindingId, &FunctionUses)],
        open: &FxHashSet<GenericId>,
    ) -> Vec<Substitution> {
        let mut passed: Vec<Substitution> = Vec::new();
        for (_, entry) in group {
            for used in entry.traced_uses() {
                let literals: Substitution = (entry.params.iter().zip(&used.types))
                    .filter(|(param, _)| open.contains(param))
                    .filter_map(|(param, ty)| Some((*param, ty.clone()?)))
                    .collect();
                if !passed.contains(&literals) {
                    passed.push(literals);
                }
            }
        }
        passed
    }
}
