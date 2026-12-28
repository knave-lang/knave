use super::bound_paths::BoundPaths;
use super::type_spelling::TypeSpelling;
use crate::core::BindingId;
use crate::emit::types::lifetimes::TypePlace;
use crate::types::{Type, TypedProgram};

pub(in crate::emit::types) struct ProjectedTypes<'t> {
    program: &'t TypedProgram,
    bounds: BoundPaths<'t>,
    types: &'t dyn TypeSpelling,
}

impl<'t> ProjectedTypes<'t> {
    pub(in crate::emit::types) fn new(
        program: &'t TypedProgram,
        bounds: BoundPaths<'t>,
        types: &'t dyn TypeSpelling,
    ) -> Self {
        Self {
            program,
            bounds,
            types,
        }
    }

    pub(in crate::emit::types) fn show(
        &self,
        binding: BindingId,
        arguments: &[Type],
        place: &TypePlace,
    ) -> String {
        let projections = self.program.declarations.traits().table().projections();
        let projected = Type::Named(binding, arguments.to_vec());
        if let Some(normalized) = projections.normalize(&projected) {
            return self.types.show_at(&normalized, place);
        }
        let associated = projections
            .associated(binding)
            .expect("a projection names a declared associated type");
        let owner = &arguments[0];
        format!(
            "<{} as {}>::{}",
            self.types.show_at(owner, &place.inner()),
            self.bounds.of_owner(owner, associated.trait_binding),
            associated.rust_name
        )
    }
}
