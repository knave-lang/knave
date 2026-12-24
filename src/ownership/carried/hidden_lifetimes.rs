use crate::core::BindingId;
use crate::types::{Type, TypedProgram};

#[derive(Clone, Copy)]
pub struct HiddenLifetimes<'p> {
    program: &'p TypedProgram,
}

impl<'p> HiddenLifetimes<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self { program }
    }

    pub fn are_in(self, ty: &Type) -> bool {
        self.program.borrow_lifetimes(ty) > 0
    }

    pub fn are_declared_by(self, binding: BindingId) -> bool {
        self.are_in(&Type::Named(binding, Vec::new()))
    }

    pub fn are_captured_by(self, binding: BindingId) -> bool {
        let rust_types = self.program.declarations.types().rust_types();
        rust_types.is_opaque(binding)
    }

    pub fn may_be_in(self, binding: BindingId) -> bool {
        self.are_declared_by(binding) || self.are_captured_by(binding)
    }
}
