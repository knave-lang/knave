use std::rc::Rc;

use super::{DeclarationSource, FactSource, GenericSource, ReportSource, SubstitutionSource};
use crate::core::{FieldLabel, RustTemplate};
use crate::diagnostic::Diagnostic;
use crate::source::Span;
use crate::types::RustTypeTable;
use crate::types::callee_borrows::CalleeBorrows;
use crate::types::declarations::TraitDeclarations;
use crate::types::definition_order::DefinitionOrder;
use crate::types::forms::{
    MacroFieldReads, MacroOriginLookups, SharedPassingRules, TemplateSchemes, TypeTextRecords,
};
use crate::types::passing::{SharedCall, SharedGroup, SharedMemberPassing, SharedVariableGroup};
use crate::types::structural_use_records::StructuralUseRecords;
use crate::types::structural_uses::{ImplBoundUse, StructuralUse, StructuralUses};
use crate::types::templates::{TemplateBorrows, TemplateName};
use crate::types::ty::Scheme;
use crate::types::typed::TypedExpr;
use crate::types::typing_records::TypingRecords;

pub(in crate::types) trait RecordSource {
    fn records(&self) -> &TypingRecords;
    fn records_mut(&mut self) -> &mut TypingRecords;
    fn templates_beside_rust_types(&mut self) -> (&mut TemplateBorrows, &RustTypeTable);
    fn structural_uses_beside_order(&mut self) -> (&mut StructuralUses, &DefinitionOrder);
}

impl<C: RecordSource> TypeTextRecords for C {
    fn note_type_text(&mut self) {
        self.records_mut().holds_infer_forms = true;
    }
}

impl<C: RecordSource + FactSource> MacroFieldReads for C {
    fn record_macro_field_read(&mut self, label: &FieldLabel, span: Span) {
        if let (None, Some(name)) = (self.macro_name(label.span), self.macro_name(span)) {
            self.records_mut().macro_field_reads.insert(span, name);
        }
    }
}

impl<C: RecordSource + GenericSource + ReportSource> TemplateSchemes for C {
    fn lower_template(&mut self, template: &RustTemplate) -> Result<Scheme, Diagnostic> {
        let lowered = self.written_schemes().lower_inline_template(template)?;
        Ok(lowered.reported_into(&mut self.reports_mut().diagnostics))
    }

    fn register_inline(&mut self, text: &Rc<str>, scheme: &Scheme) {
        let (templates, rust_types) = self.templates_beside_rust_types();
        templates.register(TemplateName::Inline(text), scheme, rust_types);
    }
}

impl<C: RecordSource + FactSource + SubstitutionSource> SharedPassingRules for C {
    fn shared_variable_group<'g>(
        &'g self,
        group: &'g SharedGroup,
        callee: Option<&'g TypedExpr>,
    ) -> SharedVariableGroup<'g> {
        let callee = CalleeBorrows::new(callee, &self.records().template_borrows);
        let call = SharedCall { group, callee };
        SharedVariableGroup::new(call, self.passing_tables(), self.unifier())
    }

    fn shared_member_passing<'g>(
        &'g self,
        callee: Option<&'g TypedExpr>,
    ) -> SharedMemberPassing<'g> {
        let callee = CalleeBorrows::new(callee, &self.records().template_borrows);
        SharedMemberPassing::new(self.place_types(), self.unifier(), callee)
    }
}

impl<C: RecordSource + DeclarationSource> StructuralUseRecords for C {
    fn trait_declarations(&self) -> &TraitDeclarations {
        self.declarations().traits()
    }

    fn record_impl_use(&mut self, used: ImplBoundUse) {
        self.records_mut().structural_uses.record_impl_use(used);
    }

    fn record_recursive_group_use(&mut self, used: StructuralUse) {
        let (uses, order) = self.structural_uses_beside_order();
        uses.record(order.recursive_group(), used);
    }

    fn mark_path_clash_reported(&mut self, clash: StructuralUse) -> bool {
        self.records_mut().structural_uses.first_report_of(clash)
    }
}
