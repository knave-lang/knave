use std::collections::hash_map::Entry;

use rustc_hash::{FxHashMap, FxHashSet};

use super::function_uses::{FunctionUses, UseTypes};
use super::ty::{GenericId, Type};
use crate::core::BindingId;

#[derive(Default)]
pub(super) struct UseAgreement {
    agreed: FxHashMap<GenericId, Type>,
    disputed: FxHashSet<GenericId>,
}

impl UseAgreement {
    pub(super) fn of(group: &[(BindingId, &FunctionUses)]) -> FxHashMap<GenericId, Type> {
        if group.iter().any(|(_, entry)| entry.written) {
            return FxHashMap::default();
        }
        let mut agreement = Self::default();
        agreement.count(group);
        agreement.settled(group)
    }

    fn count(&mut self, group: &[(BindingId, &FunctionUses)]) {
        let holds_literal = group.iter().any(|(_, entry)| !entry.literal.is_empty());
        for (_, entry) in group {
            for used in &entry.uses {
                self.count_use(entry, used);
                if !holds_literal && !self.disputed.is_empty() {
                    return;
                }
            }
        }
    }

    fn count_use(&mut self, entry: &FunctionUses, used: &UseTypes) {
        for (index, param) in entry.params.iter().enumerate() {
            match used.traced(index) {
                Some(types) if used.matched && types.iter().all(Type::is_concrete) => {
                    for ty in types {
                        self.count_type(*param, ty);
                    }
                }
                _ => {
                    self.disputed.insert(*param);
                }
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
        let agrees_whole = (group.iter().flat_map(|(_, entry)| &entry.params))
            .all(|param| self.agreed.contains_key(param));
        if !agrees_whole {
            self.agreed
                .retain(|param, _| group.iter().any(|(_, entry)| entry.is_literal(*param)));
        }
        self.agreed
    }
}

#[cfg(test)]
mod tests {
    use super::UseAgreement;
    use crate::core::{BindingId, PrimitiveType};
    use crate::types::function_uses::{FunctionUses, UseKind, UseTypes};
    use crate::types::{GenericId, Type};

    struct AgreementFixture;

    impl AgreementFixture {
        fn agrees_on(ty: Type, matched: bool) -> bool {
            let literal = GenericId::new(0);
            let entry = FunctionUses {
                params: vec![literal],
                literal: vec![(literal, PrimitiveType::I64)],
                body: Type::Generic(literal),
                sites: Vec::new(),
                uses: vec![UseTypes {
                    types: vec![Some(ty)],
                    through_caller: Box::default(),
                    matched,
                    kind: UseKind::Call,
                }],
                written: false,
            };
            !UseAgreement::of(&[(BindingId::from_index(0), &entry)]).is_empty()
        }
    }

    #[test]
    fn a_matched_use_of_a_concrete_type_agrees() {
        assert!(AgreementFixture::agrees_on(
            Type::Primitive(PrimitiveType::U8),
            true
        ));
    }

    #[test]
    fn an_unmatched_use_does_not_agree() {
        assert!(!AgreementFixture::agrees_on(
            Type::Primitive(PrimitiveType::U8),
            false
        ));
    }

    #[test]
    fn a_use_of_a_type_parameter_does_not_agree() {
        let type_parameter = Type::Generic(GenericId::new(1));
        assert!(!AgreementFixture::agrees_on(type_parameter, true));
    }
}
