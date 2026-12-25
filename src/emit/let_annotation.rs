use super::rust_fallback::RustFallback;
use super::type_context::TypeContext;
use super::types::{RustTypes, TypePosition};
use crate::types::{RustTypeTable, Type, TypedBinder, TypedProgram};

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
        (binder.annotated && !self.is_opaque(&binder.ty)) || self.is_needed(&binder.ty)
    }

    pub(super) fn is_opaque(&self, bound: &Type) -> bool {
        matches!(bound, Type::Named(binding, _) if self.rust_types().is_opaque(*binding))
    }

    fn is_needed(&self, bound: &Type) -> bool {
        match bound {
            Type::Primitive(primitive) => {
                primitive.is_integer() && *primitive != RustFallback::INTEGER
            }
            Type::Named(binding, arguments) => {
                !self.rust_types().is_opaque(*binding)
                    && arguments.iter().any(|argument| self.is_needed(argument))
            }
            _ => false,
        }
    }

    fn rust_types(&self) -> &'a RustTypeTable {
        self.program.declarations.types().rust_types()
    }
}
