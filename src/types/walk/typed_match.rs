use crate::types::{TypedArm, TypedBinder, TypedMatch, TypedProgram};

impl TypedMatch {
    pub fn sole_sure_arm(&self, program: &TypedProgram) -> Option<&TypedArm> {
        let enums = program.declarations.types().enums();
        match self.arms.as_slice() {
            [arm] if arm.pattern.is_sure(&program.bindings, enums) => Some(arm),
            _ => None,
        }
    }

    pub fn sole_name(&self) -> Option<&TypedBinder> {
        match self.arms.as_slice() {
            [arm] => arm.pattern.name(),
            _ => None,
        }
    }

    pub fn stored_binders<'m>(&self, arm: &'m TypedArm) -> Vec<&'m TypedBinder> {
        let binds_the_whole = arm.pattern.name().is_some();
        if binds_the_whole || !self.value.ty.is_reference() {
            arm.pattern.binders()
        } else {
            Vec::new()
        }
    }

    pub fn reachable_arms(&self) -> impl Iterator<Item = &TypedArm> {
        let unreachable = &self.coverage.unreachable_positions;
        let arms = self.arms.iter().enumerate();
        arms.filter_map(|(position, arm)| (!unreachable.contains(&position)).then_some(arm))
    }
}
