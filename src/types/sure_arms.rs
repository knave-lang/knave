use super::EnumTable;
use super::TypedProgram;
use super::typed::{TypedArm, TypedMatch};
use crate::core::BindingArena;

pub struct SureArms<'a> {
    bindings: &'a BindingArena,
    enums: &'a EnumTable,
}

impl<'a> From<&'a TypedProgram> for SureArms<'a> {
    fn from(program: &'a TypedProgram) -> Self {
        Self {
            bindings: &program.bindings,
            enums: program.declarations.types().enums(),
        }
    }
}

impl SureArms<'_> {
    pub fn sole_of<'e>(&self, matched: &'e TypedMatch) -> Option<&'e TypedArm> {
        match matched.arms.as_slice() {
            [arm] if arm.pattern.is_sure(self.bindings, self.enums) => Some(arm),
            _ => None,
        }
    }
}
