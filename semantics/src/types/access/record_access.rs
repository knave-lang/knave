use std::rc::Rc;

use super::{DeclarationAccess, FactAccess, GenericAccess, ReportAccess, SubstitutionAccess};
use crate::core::{FieldLabel, RustTemplate};
use crate::diagnostic::Diagnostic;
use crate::source::Span;
use crate::types::callee_borrows::CalleeBorrows;
use crate::types::declarations::{Declarations, TraitDeclarations};
use crate::types::definition_order::DefinitionOrder;
use crate::types::expected_borrow::ExpectedBorrow;
use crate::types::forms::{
    ExpectedBorrows, MacroFieldReads, MacroOriginLookups, SharedPassingRules, TemplateSchemes,
    TypeTextRecords,
};
use crate::types::passing::{SharedCall, SharedGroup, SharedMemberPassing, SharedVariableGroup};
use crate::types::structural_use_records::StructuralUseRecords;
use crate::types::structural_uses::{ImplBoundUse, StructuralUse, StructuralUses};
use crate::types::templates::{TemplateBorrows, TemplateName};
use crate::types::ty::{Scheme, Type};
use crate::types::typed::TypedExpr;
use crate::types::typing_records::TypingRecords;

pub(in crate::types) trait RecordAccess {
    fn records(&self) -> &TypingRecords;
    fn records_mut(&mut self) -> &mut TypingRecords;
    fn templates_beside_declarations(&mut self) -> (&mut TemplateBorrows, &Declarations);
    fn structural_uses_beside_order(&mut self) -> (&mut StructuralUses, &DefinitionOrder);
}

impl<C: RecordAccess> TypeTextRecords for C {
    fn note_type_text(&mut self) {
        self.records_mut().holds_infer_forms = true;
    }
}

impl<C: RecordAccess + FactAccess> MacroFieldReads for C {
    fn record_macro_field_read(&mut self, label: &FieldLabel, span: Span) {
        if let (None, Some(name)) = (self.macro_name(label.span), self.macro_name(span)) {
            self.records_mut().macros.record_field_reader(span, name);
        }
    }
}

impl<C: RecordAccess + FactAccess + SubstitutionAccess> ExpectedBorrows for C {
    fn fit_borrow(&mut self, value: TypedExpr, expected: &Type) -> TypedExpr {
        let fitted =
            ExpectedBorrow::new(self.passing_tables(), self.unifier()).fit(value, expected);
        fitted.recorded_in(&mut self.records_mut().coercions)
    }

    fn fit_result_of_an_earlier_round(&mut self, value: TypedExpr, expected: &Type) -> TypedExpr {
        let fitted = ExpectedBorrow::new(self.passing_tables(), self.unifier())
            .fit_behind_every_layer(value, expected);
        fitted.recorded_in(&mut self.records_mut().coercions)
    }
}

impl<C: RecordAccess + FactAccess + GenericAccess + ReportAccess> TemplateSchemes for C {
    fn lower_template(&mut self, template: &RustTemplate) -> Result<Scheme, Diagnostic> {
        let lowered = self.written_schemes().lower_inline_template(template)?;
        Ok(lowered.reported_into(&mut self.reports_mut().diagnostics))
    }

    fn register_inline(&mut self, template: &Rc<RustTemplate>, scheme: &Scheme) {
        let (borrows, declarations) = self.templates_beside_declarations();
        let name = TemplateName::inline(template, scheme, declarations);
        borrows.register(name, scheme, declarations.types().rust_types());
    }

    fn record_inline_template(&mut self, span: Span) {
        let origins = &self.collected().call_origins;
        let is_of_the_prelude = origins.is_introduced_by_the_prelude(span);
        if !is_of_the_prelude {
            self.records_mut().macros.record_program_template(span);
        }
    }
}

impl<C: RecordAccess + FactAccess + SubstitutionAccess> SharedPassingRules for C {
    fn shared_variable_group<'g>(
        &'g self,
        group: &'g SharedGroup,
        callee: Option<&'g TypedExpr>,
    ) -> SharedVariableGroup<'g> {
        let callee = CalleeBorrows::new(callee, &self.records().templates.borrows);
        let call = SharedCall { group, callee };
        SharedVariableGroup::new(call, self.passing_tables(), self.unifier())
    }

    fn shared_member_passing<'g>(
        &'g self,
        callee: Option<&'g TypedExpr>,
    ) -> SharedMemberPassing<'g> {
        let callee = CalleeBorrows::new(callee, &self.records().templates.borrows);
        SharedMemberPassing::new(self.place_types(), self.unifier(), callee)
    }
}

impl<C: RecordAccess + DeclarationAccess> StructuralUseRecords for C {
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
