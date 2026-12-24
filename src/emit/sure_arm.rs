use crate::types::{TypedArm, TypedMatch, TypedProgram};

pub struct SureArm;

impl SureArm {
    pub fn sole_of<'m>(matched: &'m TypedMatch, program: &TypedProgram) -> Option<&'m TypedArm> {
        let enums = program.declarations.types().enums();
        match matched.arms.as_slice() {
            [arm] if arm.pattern.is_sure(&program.bindings, enums) => Some(arm),
            _ => None,
        }
    }
}
