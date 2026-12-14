use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::types::{Borrow, GenericId, HeldGenerics, RustType, Type, TypedArgument, TypedProgram};

#[derive(Default)]
pub(super) struct ViewPassing {
    slice: Option<BindingId>,
    passed: FxHashSet<PassedView>,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) struct PassedView {
    generic: GenericId,
    referent: Option<GenericId>,
}

impl ViewPassing {
    pub(super) fn of(program: &TypedProgram) -> Self {
        let rust_types = program.declarations.types().rust_types();
        Self {
            slice: rust_types.binding_with_template(RustType::SLICE_TEMPLATE),
            passed: FxHashSet::default(),
        }
    }

    pub(super) fn note(&mut self, param: &Type, argument: &TypedArgument) {
        if let Some(view) = self.passed_view(param, argument) {
            self.passed.insert(view);
        }
    }

    pub(super) fn passed_any(&self) -> bool {
        !self.passed.is_empty()
    }

    pub(super) fn views_to_borrow(&self, held: &HeldGenerics) -> FxHashSet<PassedView> {
        (self.passed.iter())
            .filter(|view| {
                held.holds(view.generic)
                    && !view.referent.is_some_and(|referent| held.holds(referent))
            })
            .copied()
            .collect()
    }

    pub(super) fn passed_view(&self, param: &Type, argument: &TypedArgument) -> Option<PassedView> {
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
        let referent = match **referent {
            Type::Generic(referent) => Some(referent),
            _ => None,
        };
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
