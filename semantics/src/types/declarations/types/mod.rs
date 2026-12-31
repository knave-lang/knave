mod collected_enum;
mod collected_struct;
mod declared_types;
mod structs;
mod type_declaration_collector;
mod type_declarations;
mod type_declarations_builder;

pub(in crate::types) use collected_enum::CollectedEnum;
pub(in crate::types) use collected_struct::CollectedStruct;
pub use declared_types::DeclaredTypes;
pub use structs::{StoringConstructor, StructDefinition, StructTable, UnderlyingStruct};
pub(in crate::types) use type_declaration_collector::TypeDeclarationCollector;
pub use type_declarations::TypeDeclarations;
pub(super) use type_declarations_builder::TypeDeclarationsBuilder;
