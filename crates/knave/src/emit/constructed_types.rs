use super::constructor_template::ConstructorTemplate;
use crate::types::{RustTypeTable, Type, TypedProgram};

#[derive(Clone, Copy)]
pub(super) struct ConstructedTypes<'a> {
    rust_types: &'a RustTypeTable,
}

impl<'a> ConstructedTypes<'a> {
    pub(super) fn new(program: &'a TypedProgram) -> Self {
        Self {
            rust_types: program.declarations.types().rust_types(),
        }
    }

    pub(super) fn is_borrowed_slice(&self, ty: &Type) -> bool {
        self.borrowed_item(ty).is_some()
    }

    pub(super) fn holds_argument(
        &self,
        constructed: &Type,
        constructor: &ConstructorTemplate,
        (position, argument): (usize, &Type),
    ) -> bool {
        let part = self
            .borrowed_item(constructed)
            .or_else(|| self.spelled_part(constructed, constructor.text(), position));
        constructed == argument || part == Some(argument)
    }

    fn borrowed_item<'t>(&self, ty: &'t Type) -> Option<&'t Type> {
        let Type::Ref(_, referent) = ty else {
            return None;
        };
        match referent.as_ref() {
            Type::Named(binding, items) if self.rust_types.is_slice(*binding) => items.first(),
            _ => None,
        }
    }

    fn spelled_part<'t>(&self, ty: &'t Type, template: &str, position: usize) -> Option<&'t Type> {
        let Type::Named(binding, parts) = ty else {
            return None;
        };
        let rust_type = self.rust_types.get(*binding)?;
        rust_type
            .has_template(template)
            .then(|| parts.get(position))
            .flatten()
    }
}
