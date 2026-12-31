use super::construction::{Construction, ConstructionPart};
use super::construction_form::ConstructionForm;
use super::signatures::Signatures;
use crate::core::{BindingId, ParsedTemplate, RustTemplate, TextOrigin, VectorTemplate};
use crate::emit::called_templates::CalledTemplates;
use crate::emit::plan::EmitPlan;
use crate::emit::shared_functions::sources::FunctionSources;
use crate::types::{
    DeclaredHolders, EnumCases, FieldOrder, PassedCall, Type, TypedExpr, TypedExprKind,
    TypedProgram,
};

pub(in crate::emit) struct ConstructionReader<'a> {
    program: &'a TypedProgram,
    signatures: Signatures<'a>,
    templates: CalledTemplates<'a>,
    sources: FunctionSources<'a>,
    holders: DeclaredHolders<'a>,
}

impl<'a> ConstructionReader<'a> {
    pub(in crate::emit) fn new(program: &'a TypedProgram, plan: &'a EmitPlan<'a>) -> Self {
        Self {
            program,
            signatures: Signatures::new(program, plan),
            templates: CalledTemplates::new(program, plan),
            sources: FunctionSources::new(program, plan),
            holders: DeclaredHolders::new(program.declarations.types(), &program.bindings),
        }
    }

    pub(in crate::emit) fn read<'e>(&self, value: &'e TypedExpr) -> Option<Construction<'e>> {
        match &value.kind {
            TypedExprKind::Variant(variant, payloads, order) => {
                self.of_variant(*variant, payloads, order)
            }
            TypedExprKind::Call(..) => self.of_template(PassedCall::of(value)?),
            _ => None,
        }
    }

    fn of_variant<'e>(
        &self,
        variant: BindingId,
        payloads: &'e [TypedExpr],
        order: &FieldOrder,
    ) -> Option<Construction<'e>> {
        let declared = self.holders.payloads(variant)?;
        let holder = declared.holder();
        let parts = payloads.iter().enumerate().map(|(written, value)| {
            let stored = declared.types()[order.field_of(written)];
            self.part(self.without_compiler_box(stored, &value.ty).clone(), value)
        });
        Some(Construction {
            generics: declared.generics().collect(),
            parts: parts.collect(),
            result: holder,
            form: self.variant_form(variant),
        })
    }

    fn variant_form(&self, variant: BindingId) -> ConstructionForm {
        let cases = EnumCases::new(self.program.declarations.types(), &self.program.bindings);
        let has_labels =
            (cases.case(variant)).is_some_and(|(_, case)| case.field_labels().is_some());
        if has_labels {
            ConstructionForm::Fields
        } else {
            ConstructionForm::Arguments
        }
    }

    fn without_compiler_box<'t>(&self, stored: &'t Type, payload: &Type) -> &'t Type {
        let is_boxed_by_the_compiler = self.program.is_box(stored) && !self.program.is_box(payload);
        match stored {
            Type::Named(_, content) if is_boxed_by_the_compiler => &content[0],
            _ => stored,
        }
    }

    fn of_template<'e>(&self, call: PassedCall<'e>) -> Option<Construction<'e>> {
        let template = self.templates.of(call.callee)?;
        let signature = self.signatures.of(call.callee)?;
        let Type::Function(_, parameters, result) = &signature.body else {
            return None;
        };
        let constructs =
            template.origin == TextOrigin::Embedded && Self::holds_each(parameters, result);
        let arguments = call.arguments.iter().map(|argument| &argument.value);
        let parts = (parameters.iter().cloned().zip(arguments))
            .map(|(declared, value)| self.part(declared, value));
        constructs.then(|| Construction {
            generics: signature.params.iter().map(|param| param.id).collect(),
            result: result.as_ref().clone(),
            parts: parts.collect(),
            form: Self::template_form(&template),
        })
    }

    fn part<'e>(&self, declared: Type, value: &'e TypedExpr) -> ConstructionPart<'e> {
        ConstructionPart {
            declared,
            value,
            is_closure_literal: self.sources.emits_closure_literal(value),
        }
    }

    fn holds_each(parameters: &[Type], result: &Type) -> bool {
        let held = result.parts();
        parameters.iter().all(|parameter| held.contains(&parameter))
    }

    fn template_form(template: &RustTemplate) -> ConstructionForm {
        if template.template.starts_with(Self::OPENING_OF_A_BLOCK) {
            ConstructionForm::Inserts
        } else if Self::is_array(template) {
            ConstructionForm::Array
        } else {
            ConstructionForm::Arguments
        }
    }

    const OPENING_OF_A_BLOCK: &'static str = "{{";

    fn is_array(template: &RustTemplate) -> bool {
        ParsedTemplate::parse(&template.template).is_ok_and(|parsed| {
            let operation = parsed.operation();
            (operation.expression()).is_ok_and(VectorTemplate::lists_only_arguments)
        })
    }
}
