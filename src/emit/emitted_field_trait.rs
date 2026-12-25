use crate::types::FieldTraitPlan;

pub(super) struct FieldTrait<'p> {
    pub(super) name: String,
    pub(super) path: String,
    pub(super) getter: String,
    pub(super) changing_getter: String,
    pub(super) plan: &'p FieldTraitPlan,
}

pub(super) struct ImplementingType {
    pub(super) name: String,
    pub(super) generics: String,
}
