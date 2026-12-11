use crate::types::declarations::{TraitDeclarationCollector, TypeDeclarationCollector};
use crate::types::definition_signatures::DefinitionSignatures;
use crate::types::implementation_check::ImplementationCheck;
use crate::types::implementation_collector::ImplementationCollector;

pub(in crate::types) trait DeclarationLowerings {
    fn type_collector(&mut self) -> TypeDeclarationCollector<'_>;
    fn trait_collector(&mut self) -> TraitDeclarationCollector<'_>;
    fn written_schemes(&mut self) -> DefinitionSignatures<'_>;
    fn implementation_check(&self) -> ImplementationCheck<'_>;
    fn implementation_collector(&self) -> ImplementationCollector<'_>;
}
