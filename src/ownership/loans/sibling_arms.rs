use crate::types::{TypedArm, TypedBinder, TypedMatch};

pub(super) struct SiblingArms<'m> {
    matched: &'m TypedMatch,
    arm: &'m TypedArm,
}

impl<'m> SiblingArms<'m> {
    pub(super) fn of(matched: &'m TypedMatch, arm: &'m TypedArm) -> Self {
        Self { matched, arm }
    }

    pub(super) fn binders(self) -> impl Iterator<Item = &'m TypedBinder> {
        let siblings = (self.matched.arms.iter()).filter(move |arm| !std::ptr::eq(*arm, self.arm));
        siblings.flat_map(|arm| arm.pattern.binders())
    }
}
