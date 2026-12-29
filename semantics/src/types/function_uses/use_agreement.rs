use std::collections::hash_map::Entry;

use rustc_hash::{FxHashMap, FxHashSet};

use super::function_uses::FunctionUses;
use crate::core::BindingId;
use crate::types::ty::{GenericId, Type};

#[derive(Default)]
pub(in crate::types) struct UseAgreement {
    agreed: FxHashMap<GenericId, Type>,
    disputed: FxHashSet<GenericId>,
}

impl UseAgreement {
    pub(in crate::types) fn of(group: &[(BindingId, &FunctionUses)]) -> FxHashMap<GenericId, Type> {
        if group.iter().any(|(_, entry)| entry.target().is_written()) {
            return FxHashMap::default();
        }
        let mut agreement = Self::default();
        agreement.count(group);
        agreement.settled(group)
    }

    fn count(&mut self, group: &[(BindingId, &FunctionUses)]) {
        let holds_literal = (group.iter()).any(|(_, entry)| !entry.target().literals().is_empty());
        for (_, entry) in group {
            for param in entry.target().params() {
                self.count_uses(*param, entry);
                if !holds_literal && !self.disputed.is_empty() {
                    return;
                }
            }
        }
    }

    fn count_uses(&mut self, param: GenericId, entry: &FunctionUses) {
        for (_, used) in entry.uses_of(param) {
            let Some(types) = used.decided(param) else {
                self.disputed.insert(param);
                return;
            };
            for ty in types {
                self.count_type(param, ty);
            }
        }
    }

    fn count_type(&mut self, param: GenericId, ty: &Type) {
        match self.agreed.entry(param) {
            Entry::Occupied(known) => {
                if known.get() != ty {
                    self.disputed.insert(param);
                }
            }
            Entry::Vacant(open) => {
                open.insert(ty.clone());
            }
        }
    }

    fn settled(mut self, group: &[(BindingId, &FunctionUses)]) -> FxHashMap<GenericId, Type> {
        let disputed = self.disputed;
        self.agreed.retain(|param, _| !disputed.contains(param));
        let agrees_whole = (group.iter().flat_map(|(_, entry)| entry.target().params()))
            .all(|param| self.agreed.contains_key(param));
        if !agrees_whole {
            self.agreed.retain(|param, _| {
                (group.iter()).any(|(_, entry)| entry.target().literals().contains(*param))
            });
        }
        self.agreed
    }
}

#[cfg(test)]
mod tests {
    use super::UseAgreement;
    use crate::core::{BindingId, PrimitiveType};
    use crate::types::function_uses::FunctionUses;
    use crate::types::function_uses::FunctionUsesFixture;
    use crate::types::{GenericId, Type};

    struct AgreementFixture;

    impl AgreementFixture {
        fn agrees_on(uses: &FunctionUses) -> bool {
            !UseAgreement::of(&[(BindingId::from_index(0), uses)]).is_empty()
        }
    }

    #[test]
    fn a_matched_use_of_a_concrete_type_agrees() {
        let uses = FunctionUsesFixture::new().called_with(Type::Primitive(PrimitiveType::U8));
        assert!(AgreementFixture::agrees_on(&uses));
    }

    #[test]
    fn an_unmatched_use_does_not_agree() {
        let uses =
            FunctionUsesFixture::new().called_as(Type::Primitive(PrimitiveType::U8), Type::unit());
        assert!(!AgreementFixture::agrees_on(&uses));
    }

    #[test]
    fn a_use_of_a_type_parameter_does_not_agree() {
        let type_parameter = Type::Generic(GenericId::new(1));
        let uses = FunctionUsesFixture::new().called_with(type_parameter);
        assert!(!AgreementFixture::agrees_on(&uses));
    }

    #[test]
    fn a_use_of_a_type_parameter_disputes_a_concrete_use() {
        let concrete = Type::Primitive(PrimitiveType::U8);
        let type_parameter = Type::Generic(GenericId::new(1));
        let uses = FunctionUsesFixture::new().called_with_each([concrete, type_parameter]);
        assert!(!AgreementFixture::agrees_on(&uses));
    }
}
