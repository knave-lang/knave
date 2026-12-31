use std::collections::BTreeMap;

use super::field_trait_bindings::FieldTraitBindings;
use crate::core::BindingId;
use crate::types::read_kind::ReadKind;
use crate::types::ty::Type;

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
}

impl FieldTraitPlan {
    pub fn owners(&self) -> impl Iterator<Item = BindingId> {
        (self.implementors.iter()).filter_map(|implementor| match implementor {
            Type::Named(owner, _) => Some(*owner),
            _ => None,
        })
    }

    pub fn first_owner(&self) -> Option<BindingId> {
        self.owners().next()
    }

    fn settle_text(&mut self, settled: impl Fn(&Type) -> Type) {
        if self.kind == ReadKind::BorrowOfStruct
            && let Type::Ref(_, field) = &self.read
            && let Type::Ref(..) = settled(field)
        {
            self.kind = ReadKind::StoredBorrow;
        }
        self.read = settled(&self.read);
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

    pub fn plans_reading<'t>(&'t self, label: &'t str) -> impl Iterator<Item = &'t FieldTraitPlan> {
        (self.plans.iter())
            .filter(move |(binding, _)| {
                (self.bindings.field_of(**binding)).is_some_and(|field| field.as_ref() == label)
            })
            .map(|(_, plan)| plan)
    }

    pub(in crate::types) fn settle_text(
        &mut self,
        settled: impl Fn(BindingId, &str, &Type) -> Type,
    ) {
        for (binding, plan) in &mut self.plans {
            let field = self.bindings.field_of(*binding);
            if let (Some(owner), Some(field)) = (plan.first_owner(), field) {
                plan.settle_text(|ty| settled(owner, field, ty));
            }
        }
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
