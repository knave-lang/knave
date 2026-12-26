use super::trait_declarations::TraitDeclarations;
use super::trait_declarations_builder::TraitDeclarationsBuilder;
use super::type_declarations::TypeDeclarations;
use super::type_declarations_builder::TypeDeclarationsBuilder;
use crate::types::fields::PrivateStructs;
use crate::types::projections_builder::ProjectionsBuilder;
use crate::types::traits::DerivesBuilder;
use crate::types::written_bodies::WrittenBodies;

pub(in crate::types) struct DeclarationsBuilder<'a> {
    types: &'a mut TypeDeclarations,
    traits: &'a mut TraitDeclarations,
    written: &'a mut WrittenBodies,
}

impl<'a> DeclarationsBuilder<'a> {
    pub(in crate::types) fn new(
        types: &'a mut TypeDeclarations,
        traits: &'a mut TraitDeclarations,
        written: &'a mut WrittenBodies,
    ) -> Self {
        Self {
            types,
            traits,
            written,
        }
    }

    pub(in crate::types) fn types(self) -> TypeDeclarationsBuilder<'a> {
        TypeDeclarationsBuilder::new(self.types)
    }

    pub(in crate::types) fn private_structs(self) -> &'a mut PrivateStructs {
        &mut self.types.private_structs
    }

    pub(in crate::types) fn traits(self) -> TraitDeclarationsBuilder<'a> {
        TraitDeclarationsBuilder::new(self.traits)
    }

    pub(in crate::types) fn projections(self) -> ProjectionsBuilder<'a> {
        ProjectionsBuilder::new(&mut self.traits.table)
    }

    pub(in crate::types) fn derives(self) -> DerivesBuilder<'a> {
        DerivesBuilder::new(self.types, self.traits)
    }

    pub(in crate::types) fn record_written_bodies(self, written: WrittenBodies) {
        *self.written = written;
    }
}
