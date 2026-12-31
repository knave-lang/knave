mod collection;
mod contents;
#[allow(clippy::module_inception)]
mod declarations;
mod declarations_builder;
#[cfg(test)]
mod declarations_fixture;
mod declared_generics;
mod declared_row;
mod enums;
mod generic_declarations;
mod generic_registry;
mod layout;
mod mismatch_helps;
mod traits;
mod type_arities;
mod types;
mod value_cycles;

pub(super) use collection::{
    CollectedRecords, CollectionReports, DeclarationCollection, DeclarationEntries,
    DeclarationLowerings, DeclarationPasses, DeclaredNames, ImplementationJudgments,
    ProjectionRecords, TraitRequirements,
};
pub(super) use contents::DeclaredPartTypes;
pub use contents::{
    DeclaredHolders, DeclaredParts, EnumCases, MutBorrows, RestoredGeneric, SharingHolders,
};
pub use declarations::Declarations;
#[cfg(test)]
pub(super) use declarations_fixture::DeclarationsFixture;
pub(super) use declared_generics::DeclaredGenerics;
pub(super) use declared_row::DeclaredRow;
pub use enums::{EnumDefinition, EnumTable, VariantDefinition, VariantPayload};
use enums::{EnumItem, LoweredPayload};
pub(super) use enums::{PayloadLowering, VariantPayloads};
pub(super) use generic_declarations::GenericDeclarations;
pub(super) use generic_registry::{AssociatedTypeNames, GenericOrigins, GenericRegistry};
use layout::BoxPlanner;
pub(super) use layout::TypeSizes;
pub use layout::{BoxedPayload, PayloadPosition};
use mismatch_helps::{MismatchHelpRow, MismatchHelps};
pub use traits::TraitDeclarations;
use traits::TraitDeclarationsBuilder;
pub(super) use traits::{
    CollectedImpl, CollectedRustTrait, CollectedTrait, DeclaredTraits, TraitDeclarationCollector,
};
pub(super) use type_arities::TypeArities;
use types::TypeDeclarationsBuilder;
pub(super) use types::{CollectedEnum, CollectedStruct, TypeDeclarationCollector};
pub use types::{
    DeclaredTypes, StoringConstructor, StructDefinition, StructTable, TypeDeclarations,
    UnderlyingStruct,
};
use value_cycles::CyclicValues;
