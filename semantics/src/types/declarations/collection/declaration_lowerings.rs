use crate::types::declarations::{
    GenericDeclarations, TraitDeclarationCollector, TypeDeclarationCollector,
};
use crate::types::implementation_collector::ImplementationCollector;
use crate::types::signatures::{DefinitionSignatures, WrittenTypeLowering};

pub(in crate::types) trait DeclarationLowerings {
    fn type_collector(&mut self) -> TypeDeclarationCollector<'_>;
    fn trait_collector(&mut self) -> TraitDeclarationCollector<'_>;
    fn written_schemes(&mut self) -> DefinitionSignatures<'_>;
    fn implementation_collector(&self) -> ImplementationCollector<'_>;
    fn generic_declarations(&mut self) -> GenericDeclarations<'_>;
    fn written_types(&mut self) -> WrittenTypeLowering<'_>;
}
