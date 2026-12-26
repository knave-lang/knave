use std::rc::Rc;

use super::{BindingAccess, DeclarationAccess};
use crate::core::{BindingId, TypeExpr};
use crate::diagnostic::Diagnostic;
use crate::source::Span;
use crate::types::copy::CopyRules;
use crate::types::declarations::GenericDeclarations;
use crate::types::definition_signatures::DefinitionSignatures;
use crate::types::fields::FieldRead;
use crate::types::forms::{AnnotationLowering, DeclaredFieldReads};
use crate::types::generalization::{Generalization, ReadVariables, SchemeGenerics};
use crate::types::generic_registry::GenericRegistry;
use crate::types::open_read::OpenRead;
use crate::types::ty::Type;
use crate::types::unsized_arguments::UnsizedArguments;
use crate::types::written_type_facts::WrittenTypeFacts;
use crate::types::written_type_lowering::WrittenTypeLowering;

pub(in crate::types) trait GenericAccess {
    fn generics(&self) -> &GenericRegistry;
    fn read_variables(&self) -> ReadVariables<'_>;
    fn scheme_generics(&self) -> SchemeGenerics<'_>;
    fn written_type_parts(&mut self) -> (WrittenTypeLowering<'_>, WrittenTypeFacts<'_>);
    fn written_schemes(&mut self) -> DefinitionSignatures<'_>;
    fn generic_declarations(&mut self) -> GenericDeclarations<'_>;
    fn generalization(&mut self, span: Span) -> Generalization<'_>;
}

impl<C: GenericAccess + BindingAccess + DeclarationAccess> AnnotationLowering for C {
    fn lower_annotation(&mut self, annotation: &TypeExpr) -> Result<Type, Diagnostic> {
        let lowered = self
            .written_type_parts()
            .0
            .lower_without_generics(annotation)?;
        UnsizedArguments::new(self.bindings(), self.declarations()).check(annotation)?;
        Ok(lowered)
    }
}

impl<C: GenericAccess + DeclarationAccess> DeclaredFieldReads for C {
    fn declared_read(
        &self,
        owner: BindingId,
        field: &str,
        arguments: &[Type],
    ) -> Option<FieldRead> {
        let copy_rules = CopyRules::new(self.declarations(), self.generics().params());
        let definition = self.declarations().types().structs.get(owner)?;
        OpenRead::new(copy_rules).instantiated(definition, field, arguments)
    }

    fn closest_field_of(&self, owner: BindingId, field: &str) -> Option<Rc<str>> {
        (self.declarations().types().structs.get(owner))
            .and_then(|definition| definition.closest_field(field))
    }

    fn closest_declared_field(&self, field: &str) -> Option<Rc<str>> {
        self.declarations().types().structs.closest_field(field)
    }
}
