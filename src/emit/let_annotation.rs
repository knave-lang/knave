use super::rust_fallback::RustFallback;
use super::type_context::TypeContext;
use super::types::{RustTypes, TypePosition};
use crate::types::{OpaqueTypes, Type, TypedBinder, TypedProgram};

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
        (binder.annotated && !self.opaque_types().is_opaque(&binder.ty))
            || self.is_needed(&binder.ty)
    }

    fn is_needed(&self, bound: &Type) -> bool {
        match bound {
            Type::Primitive(primitive) => {
                primitive.is_integer() && *primitive != RustFallback::INTEGER
            }
            Type::Named(_, arguments) => {
                !self.opaque_types().is_opaque(bound)
                    && arguments.iter().any(|argument| self.is_needed(argument))
            }
            _ => false,
        }
    }

    fn opaque_types(&self) -> OpaqueTypes<'a> {
        OpaqueTypes::new(self.program.declarations.types().rust_types())
    }
}
