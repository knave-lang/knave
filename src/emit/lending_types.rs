use crate::types::{OpaqueTypes, Type, TypedProgram};

pub struct LendingTypes<'p> {
    program: &'p TypedProgram,
    opaque: Option<OpaqueTypes<'p>>,
}

impl<'p> LendingTypes<'p> {
    pub fn with_visible_borrows(program: &'p TypedProgram) -> Self {
        Self {
            program,
            opaque: None,
        }
    }

    pub fn with_opaque_borrows(program: &'p TypedProgram) -> Self {
        let rust_types = program.declarations.types().rust_types();
        Self {
            program,
            opaque: Some(OpaqueTypes::new(rust_types)),
        }
    }

    pub fn include(&self, ty: &Type) -> bool {
        self.program.type_holds_borrow(ty)
            || (self.opaque.as_ref()).is_some_and(|opaque| opaque.occur_in(ty))
    }
}
