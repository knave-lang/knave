mod collected_enum;
mod collected_impl;
mod collected_rust_trait;
mod collected_struct;
mod collected_trait;
#[allow(clippy::module_inception)]
mod declarations;
mod declarations_builder;
#[cfg(test)]
mod declarations_fixture;
mod declared_generics;
mod declared_row;
mod declared_traits;
mod declared_types;
mod declared_variant;
mod generic_declarations;
mod trait_declaration_collector;
mod trait_declarations;
mod trait_declarations_builder;
mod type_declaration_collector;
mod type_declarations;
mod type_declarations_builder;

#[cfg(test)]
pub(super) use collected_enum::CollectedEnum;
pub(super) use collected_impl::CollectedImpl;
pub(super) use collected_rust_trait::CollectedRustTrait;
#[cfg(test)]
pub(super) use collected_struct::CollectedStruct;
#[cfg(test)]
pub(super) use collected_trait::CollectedTrait;
pub use declarations::Declarations;
#[cfg(test)]
pub(super) use declarations_fixture::DeclarationsFixture;
pub(super) use declared_generics::DeclaredGenerics;
pub(super) use declared_row::DeclaredRow;
pub(super) use declared_traits::DeclaredTraits;
pub(super) use declared_types::DeclaredTypes;
pub(super) use declared_variant::DeclaredVariant;
pub(super) use generic_declarations::GenericDeclarations;
pub(super) use trait_declaration_collector::TraitDeclarationCollector;
pub use trait_declarations::TraitDeclarations;
pub(super) use type_declaration_collector::TypeDeclarationCollector;
pub use type_declarations::TypeDeclarations;
