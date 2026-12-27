use super::TypingSession;
use crate::source::Span;
use crate::types::access::GenericAccess;
use crate::types::declarations::GenericDeclarations;
use crate::types::definition_signatures::DefinitionSignatures;
use crate::types::generalization::{Generalization, ReadVariables, SchemeGenerics};
use crate::types::generic_registry::GenericRegistry;
use crate::types::written_type_facts::WrittenTypeFacts;
use crate::types::written_type_lowering::WrittenTypeLowering;
use crate::types::written_type_owners::WrittenTypeOwners;
use crate::types::written_type_records::WrittenTypeRecords;

impl GenericAccess for TypingSession<'_> {
    fn generics(&self) -> &GenericRegistry {
        self.generics
    }

    fn read_variables(&self) -> ReadVariables<'_> {
        let fields = self.declarations.traits().rust_paths().field_traits();
        ReadVariables::new(fields.bindings(), self.unifier, self.generics)
    }

    fn scheme_generics(&self) -> SchemeGenerics<'_> {
        SchemeGenerics::new(self.read_variables(), self.generics)
    }

    fn written_type_parts(&mut self) -> (WrittenTypeLowering<'_>, WrittenTypeFacts<'_>) {
        WrittenTypeOwners {
            bindings: self.bindings,
            declarations: self.declarations,
            collected: self.collected,
            generics: GenericDeclarations::new(self.generics, self.unifier),
            records: WrittenTypeRecords {
                projection_check: &mut self.deferred.projection_check,
                diagnostics: &mut self.reports.diagnostics,
            },
        }
        .into_parts()
    }

    fn written_schemes(&mut self) -> DefinitionSignatures<'_> {
        DefinitionSignatures::new(self.written_type_parts())
    }

    fn generic_declarations(&mut self) -> GenericDeclarations<'_> {
        GenericDeclarations::new(self.generics, self.unifier)
    }

    fn generalization(&mut self, span: Span) -> Generalization<'_> {
        Generalization::new(self.unifier, self.generics, span)
    }
}
