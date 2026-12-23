use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::types::{CloneRules, CopyRules, Destructors, TypedProgram};

pub struct DestructorRules<'p> {
    pub program: &'p TypedProgram,
    pub copy: CopyRules<'p>,
    pub clone: CloneRules<'p>,
    pub destroyed: FxHashSet<BindingId>,
}

impl<'p> DestructorRules<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            copy: CopyRules::new(&program.declarations, &program.generics),
            clone: CloneRules::new(&program.declarations, &program.generics),
            destroyed: Destructors::new(program.declarations.traits()).types(),
        }
    }
}
