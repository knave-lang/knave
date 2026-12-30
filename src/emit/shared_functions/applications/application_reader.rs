use super::application::{Application, ApplicationPart};
use super::application_form::ApplicationForm;
use crate::core::{BindingId, ParsedTemplate, Piece, RustTemplate, TextOrigin, VectorTemplate};
use crate::emit::called_templates::CalledTemplates;
use crate::emit::plan::EmitPlan;
use crate::types::{
    DeclaredHolders, EnumCases, FieldOrder, PassedCall, Scheme, Type, TypedExpr, TypedExprKind,
    TypedLeaf, TypedProgram,
};

pub(in crate::emit) struct ApplicationReader<'a> {
    program: &'a TypedProgram,
    plan: &'a EmitPlan<'a>,
    templates: CalledTemplates<'a>,
    holders: DeclaredHolders<'a>,
}

impl<'a> ApplicationReader<'a> {
    pub(in crate::emit) fn new(program: &'a TypedProgram, plan: &'a EmitPlan<'a>) -> Self {
        Self {
            program,
            plan,
            templates: CalledTemplates::new(program, plan),
            holders: DeclaredHolders::new(program.declarations.types(), &program.bindings),
        }
    }

    pub(in crate::emit) fn read<'e>(&self, value: &'e TypedExpr) -> Option<Application<'e>> {
        match &value.kind {
            TypedExprKind::Variant(variant, payloads, order) => {
                self.of_variant(*variant, payloads, order)
            }
            TypedExprKind::Call(..) => self.of_call(PassedCall::of(value)?),
            _ => None,
        }
    }

    fn of_variant<'e>(
        &self,
        variant: BindingId,
        payloads: &'e [TypedExpr],
        order: &FieldOrder,
    ) -> Option<Application<'e>> {
        let declared = self.holders.payloads(variant)?;
        let holder = declared.holder();
        let parts = payloads.iter().enumerate().map(|(written, value)| {
            let stored = declared.types()[order.field_of(written)];
            ApplicationPart {
                declared: self.without_compiler_box(stored, &value.ty).clone(),
                value,
            }
        });
        Some(Application {
            generics: declared.generics().collect(),
            parts: parts.collect(),
            result: holder,
            form: self.variant_form(variant),
        })
    }

    fn variant_form(&self, variant: BindingId) -> ApplicationForm {
        let cases = EnumCases::new(self.program.declarations.types(), &self.program.bindings);
        let has_labels =
            (cases.case(variant)).is_some_and(|(_, case)| case.field_labels().is_some());
        if has_labels {
            ApplicationForm::Fields
        } else {
            ApplicationForm::Call
        }
    }

    fn without_compiler_box<'t>(&self, stored: &'t Type, payload: &Type) -> &'t Type {
        let is_boxed_by_the_compiler = self.program.is_box(stored) && !self.program.is_box(payload);
        match stored {
            Type::Named(_, content) if is_boxed_by_the_compiler => &content[0],
            _ => stored,
        }
    }

    fn of_call<'e>(&self, call: PassedCall<'e>) -> Option<Application<'e>> {
        let signature = self.signature(call.callee)?;
        let Type::Function(_, parameters, result) = &signature.body else {
            return None;
        };
        let arguments = call.arguments.iter().map(|argument| &argument.value);
        let parts = (parameters.iter().cloned().zip(arguments))
            .map(|(declared, value)| ApplicationPart { declared, value });
        Some(Application {
            generics: signature.params.iter().map(|param| param.id).collect(),
            result: result.as_ref().clone(),
            parts: parts.collect(),
            form: self.form(call),
        })
    }

    fn signature(&self, callee: &TypedExpr) -> Option<&'a Scheme> {
        match &callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(function, _)) => {
                Some(&self.plan.definition(*function)?.scheme)
            }
            TypedExprKind::Leaf(TypedLeaf::Rust(template)) => {
                let templates = self.program.templates.borrows.inline();
                templates.carried_scheme(template)
            }
            _ => None,
        }
    }

    fn form(&self, call: PassedCall<'_>) -> ApplicationForm {
        match self.templates.of(call.callee) {
            None => ApplicationForm::Call,
            Some(template) if template.origin != TextOrigin::Embedded => {
                ApplicationForm::WrittenTemplate
            }
            Some(template) if Self::is_array(&template) => ApplicationForm::Array,
            Some(_) => self.embedded_form(call),
        }
    }

    fn is_array(template: &RustTemplate) -> bool {
        ParsedTemplate::parse(&template.template).is_ok_and(|parsed| {
            let operation = parsed.operation();
            (operation.expression()).is_ok_and(VectorTemplate::lists_only_arguments)
        })
    }

    fn embedded_form(&self, call: PassedCall<'_>) -> ApplicationForm {
        let templates = &self.program.templates.borrows;
        templates.read_template(call.callee, ApplicationForm::Call, |template, _| {
            if Self::is_block(template) {
                ApplicationForm::Block
            } else if template.receives(0) {
                ApplicationForm::Method
            } else {
                ApplicationForm::Call
            }
        })
    }

    fn is_block(template: &ParsedTemplate) -> bool {
        matches!(template.pieces().first(), Some(Piece::Literal(opening)) if opening.starts_with('{'))
    }
}
