use super::rust_types::RustTypeTable;
use super::ty::Type;
use crate::core::PrimitiveType;

pub struct RustAnnotations<'a> {
    rust_types: &'a RustTypeTable,
}

impl<'a> RustAnnotations<'a> {
    pub const FALLBACK_INTEGER: PrimitiveType = PrimitiveType::I32;

    pub fn new(rust_types: &'a RustTypeTable) -> Self {
        Self { rust_types }
    }

    pub fn are_needed_by(&self, bound: &Type) -> bool {
        match bound {
            Type::Primitive(primitive) => {
                primitive.is_integer() && *primitive != Self::FALLBACK_INTEGER
            }
            Type::Named(binding, arguments) => {
                !self.rust_types.is_opaque(*binding)
                    && (arguments.iter()).any(|argument| self.are_needed_by(argument))
            }
            _ => false,
        }
    }
}
