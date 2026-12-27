use super::type_context::TypeContext;
use super::types::{RustTypes, TypePosition};
use crate::types::{OpaqueTypes, TypedBinder, TypedProgram};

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
        let rust_types = self.program.declarations.types().rust_types();
        binder.shows_its_type(OpaqueTypes::new(rust_types))
    }
}
