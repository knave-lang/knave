use crate::types::{FieldTraitPlan, ReadKind, Type};

pub(super) struct ChangedField<'p> {
    plan: &'p FieldTraitPlan,
}

impl<'p> ChangedField<'p> {
    pub(super) fn new(plan: &'p FieldTraitPlan) -> Self {
        Self { plan }
    }

    pub(super) fn ty(&self) -> &'p Type {
        match (&self.plan.read, self.plan.kind) {
            (Type::Ref(_, field), ReadKind::BorrowOfStruct) => field,
            (field, _) => field,
        }
    }
}
