use std::collections::BTreeMap;

use super::field_change_plan::FieldChangePlan;
use super::field_trait_bindings::FieldTraitBindings;
use crate::core::BindingId;
use crate::types::read_kind::ReadKind;
use crate::types::ty::{GenericId, Type};

#[derive(Default)]
pub struct FieldTraits {
    bindings: FieldTraitBindings,
    plans: BTreeMap<BindingId, FieldTraitPlan>,
}

#[derive(Clone)]
pub struct FieldTraitPlan {
    pub read: Type,
    pub kind: ReadKind,
    pub implementors: Vec<Type>,
    pub changes: FieldChangePlan,
}

impl FieldTraitPlan {
    pub fn changed_field(&self) -> &Type {
        match (&self.read, self.kind) {
            (Type::Ref(_, field), ReadKind::BorrowOfStruct) => field,
            (field, _) => field,
        }
    }
}

impl FieldTraits {
    pub const MODULE: &'static str = "field_traits";

    pub fn bindings(&self) -> &FieldTraitBindings {
        &self.bindings
    }

    pub(in crate::types) fn bindings_mut(&mut self) -> &mut FieldTraitBindings {
        &mut self.bindings
    }

    pub(in crate::types) fn settle(&mut self, binding: BindingId, plan: FieldTraitPlan) {
        self.plans.insert(binding, plan);
    }

    pub fn changes(&self, owner: GenericId, binding: BindingId) -> bool {
        (self.plans.get(&binding)).is_some_and(|plan| plan.changes.is_by(owner))
    }

    pub fn plans(&self) -> impl Iterator<Item = (BindingId, &FieldTraitPlan)> {
        self.plans.iter().map(|(binding, plan)| (*binding, plan))
    }
}

#[cfg(test)]
mod tests {
    use super::FieldTraits;
    use crate::core::BindingId;

    const HAS_NAME: BindingId = BindingId::from_index(0);

    struct FieldTraitsFixture {
        field_traits: FieldTraits,
    }

    impl FieldTraitsFixture {
        fn new() -> Self {
            let mut field_traits = FieldTraits::default();
            field_traits.bindings_mut().record("name".into(), HAS_NAME);
            Self { field_traits }
        }
    }

    #[test]
    fn finds_a_field_trait_by_field_and_by_binding() {
        let fixture = FieldTraitsFixture::new();
        assert_eq!(
            fixture.field_traits.bindings().trait_of("name"),
            Some(HAS_NAME)
        );
        assert_eq!(fixture.field_traits.bindings().trait_of("age"), None);
        assert_eq!(
            fixture
                .field_traits
                .bindings()
                .field_of(HAS_NAME)
                .map(|field| &**field),
            Some("name")
        );
    }
}
