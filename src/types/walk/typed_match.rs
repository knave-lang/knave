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

    pub fn takes_a_temporary_apart(&self) -> bool {
        !self.value.is_place() && self.sole_name().is_none()
    }

    pub fn reachable_arms(&self) -> impl Iterator<Item = &TypedArm> {
        let unreachable = &self.coverage.unreachable_positions;
        let arms = self.arms.iter().enumerate();
        arms.filter_map(|(position, arm)| (!unreachable.contains(&position)).then_some(arm))
    }
}
