use crate::core::BindingId;
use crate::types::{Borrow, GenericId, RustType, Type, TypedArgument, TypedProgram};

#[derive(Default)]
pub(super) struct ViewPassing {
    slice: Option<BindingId>,
    passed: bool,
}

pub(super) struct PassedView<'t> {
    pub(super) generic: GenericId,
    pub(super) referent: &'t Type,
}

impl ViewPassing {
    pub(super) fn of(program: &TypedProgram) -> Self {
        let rust_types = program.declarations.types().rust_types();
        Self {
            slice: rust_types.binding_with_template(RustType::SLICE_TEMPLATE),
            passed: false,
        }
    }

    pub(super) fn note(&mut self, param: &Type, argument: &TypedArgument) {
        self.passed |= self.passed_view(param, argument).is_some();
    }

    pub(super) fn passed_any(&self) -> bool {
        self.passed
    }

    pub(super) fn passed_view<'t>(
        &self,
        param: &Type,
        argument: &'t TypedArgument,
    ) -> Option<PassedView<'t>> {
        let Type::Ref(_, param_referent) = param else {
            return None;
        };
        let Type::Generic(generic) = **param_referent else {
            return None;
        };
        let Type::Ref(_, referent) = &argument.value.ty else {
            return None;
        };
        let passes_view = argument.borrow == Borrow::None && self.may_be_unsized(referent);
        passes_view.then_some(PassedView { generic, referent })
    }

    fn may_be_unsized(&self, referent: &Type) -> bool {
        match referent {
            Type::Generic(_) => true,
            Type::Named(binding, _) => Some(*binding) == self.slice,
            other => other.is_held_as_view(),
        }
    }
}
