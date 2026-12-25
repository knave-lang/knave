use crate::core::BindingId;
use crate::types::copy::CopyRules;
use crate::types::ty::Type;
use crate::types::typed::TypedProgram;

#[derive(Clone, Copy)]
pub(super) struct LoanTypes<'p> {
    program: &'p TypedProgram,
}

impl<'p> LoanTypes<'p> {
    pub(super) fn new(program: &'p TypedProgram) -> Self {
        Self { program }
    }

    pub(super) fn may_hold(&self, ty: &Type) -> bool {
        match ty {
            Type::Function(..) => true,
            Type::Named(binding, _) if self.is_opaque(*binding) => true,
            _ => self.program.type_holds_borrow(ty),
        }
    }

    fn is_opaque(&self, binding: BindingId) -> bool {
        let types = self.program.declarations.types();
        types.rust_types().is_opaque(binding)
    }

    pub(super) fn is_copied_out(&self, ty: &Type) -> bool {
        let copy = CopyRules::new(&self.program.declarations, &self.program.generics);
        copy.is_copy(ty) && !self.may_hold(ty)
    }
}
