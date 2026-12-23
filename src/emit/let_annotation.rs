use super::type_context::TypeContext;
use super::types::{RustTypes, TypePosition};
use crate::types::{RustAnnotations, RustTypeTable, Type, TypedBinder, TypedProgram};

pub(super) struct LetAnnotation<'a> {
    program: &'a TypedProgram,
}

impl<'a> LetAnnotation<'a> {
    pub(super) fn new(program: &'a TypedProgram) -> Self {
        Self { program }
    }

    pub(super) fn written(&self, binder: &TypedBinder, types: &RustTypes) -> String {
        if self.is_emitted(binder) {
            format!(": {}", types.show(&binder.ty, TypePosition::Value))
        } else {
            String::new()
        }
    }

    pub(super) fn context(&self, binder: &TypedBinder) -> TypeContext {
        if self.is_emitted(binder) {
            TypeContext::Known
        } else {
            TypeContext::Unknown
        }
    }

    pub(super) fn is_emitted(&self, binder: &TypedBinder) -> bool {
        (binder.annotated && !self.is_opaque(&binder.ty))
            || RustAnnotations::new(self.rust_types()).are_needed_by(&binder.ty)
    }

    fn is_opaque(&self, bound: &Type) -> bool {
        matches!(bound, Type::Named(binding, _) if self.rust_types().is_opaque(*binding))
    }

    fn rust_types(&self) -> &'a RustTypeTable {
        self.program.declarations.types().rust_types()
    }
}
