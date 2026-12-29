use crate::core::BindingId;
use crate::types::{CopyRules, Type, TypeDeclarations};

#[derive(Clone, Copy)]
pub(super) struct UndecidedCopies<'a> {
    copy: &'a CopyRules<'a>,
    types: &'a TypeDeclarations,
}

impl<'a> UndecidedCopies<'a> {
    pub(super) fn new(copy: &'a CopyRules<'a>, types: &'a TypeDeclarations) -> Self {
        Self { copy, types }
    }

    pub(super) fn include(&self, ty: &Type) -> bool {
        let Type::Named(named, _) = ty else {
            return false;
        };
        self.is_written_in_rust(*named)
            && !self.owns_its_items(*named)
            && !self.copies_with_its_parts(ty)
    }

    fn is_written_in_rust(&self, named: BindingId) -> bool {
        self.types.rust_types().get(named).is_some() || self.types.enums().is_rust(named)
    }

    fn owns_its_items(&self, named: BindingId) -> bool {
        let rust_types = self.types.rust_types();
        rust_types.is_vector(named)
            || rust_types.is_box(named)
            || rust_types.yielded_position(named).is_some()
            || rust_types.maps().kind(named).is_some()
    }

    fn copies_with_its_parts(&self, whole: &Type) -> bool {
        self.copy
            .path_rules()
            .hold_when(whole, |inner| (inner != whole).then_some(true))
    }
}
