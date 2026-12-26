use std::collections::BTreeMap;

use super::field_trait_bindings::FieldTraitBindings;
use super::guarded_read::GuardedRead;
use crate::core::BindingId;
use crate::types::read_kind::ReadKind;
use crate::types::ty::Type;

#[derive(Default)]
pub struct FieldTraits {
    bindings: FieldTraitBindings,
    plans: BTreeMap<BindingId, FieldTraitPlan>,
    guarded_reads: Vec<GuardedRead>,
}

#[derive(Clone)]
pub struct FieldTraitPlan {
    pub read: Type,
    pub kind: ReadKind,
    pub implementors: Vec<Type>,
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

    pub(in crate::types) fn guard(&mut self, reads: Vec<GuardedRead>) {
        self.guarded_reads = reads;
    }

    pub(in crate::types) fn guarded_reads(&self) -> &[GuardedRead] {
        &self.guarded_reads
    }

    pub fn plans(&self) -> impl Iterator<Item = (BindingId, &FieldTraitPlan)> {
        self.plans.iter().map(|(binding, plan)| (*binding, plan))
    }
}

#[cfg(test)]
mod tests {
    use super::FieldTraits;
    use crate::core::BindingId;
    use crate::types::fields::shared_field::SharedField;

    const HAS_NAME: BindingId = BindingId::from_index(0);

    struct FieldTraitsFixture {
        field_traits: FieldTraits,
    }

    impl FieldTraitsFixture {
        fn new() -> Self {
            let mut field_traits = FieldTraits::default();
            let shared = SharedField::new(HAS_NAME, Box::new([]));
            field_traits.bindings_mut().record("name".into(), shared);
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
