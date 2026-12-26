use super::emitted_argument::{Emission, EmittedArgument};
use super::filled_template::FilledTemplate;
use crate::core::{BindingId, BindingKind, ParsedTemplate, VariantInfo};
use crate::ownership::block_calls::TraitMethodCallee;
use crate::types::{ClauseChoice, PassedCall, SyntheticTemplate, TypedExpr, TypedProgram};

pub struct EmittedTemplates<'p> {
    program: &'p TypedProgram,
    clauses: ClauseChoice<'p>,
}

impl<'p> EmittedTemplates<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            clauses: ClauseChoice::new(program),
        }
    }

    pub fn arguments_of_call<'e>(&self, call: PassedCall<'e>) -> Vec<EmittedArgument<'e>> {
        let values: Vec<&TypedExpr> = call
            .arguments
            .iter()
            .map(|argument| &argument.value)
            .collect();
        self.written_by_template(call.callee, &values)
            .unwrap_or_else(|| Self::written_by_the_emitter(&values))
    }

    pub fn payloads_of_variant<'e>(
        &self,
        variant: BindingId,
        payloads: &'e [TypedExpr],
    ) -> Vec<EmittedArgument<'e>> {
        let values: Vec<&TypedExpr> = payloads.iter().collect();
        match self.template_of_variant(variant) {
            Some(template) => Self::written_by(template, &values),
            None => Self::written_by_the_emitter(&values),
        }
    }

    fn written_by_template<'e>(
        &self,
        callee: &TypedExpr,
        values: &[&'e TypedExpr],
    ) -> Option<Vec<EmittedArgument<'e>>> {
        if TraitMethodCallee::method(self.program, callee).is_some() {
            return None;
        }
        (self.clauses).read_selected_template(callee, None, |template| {
            (!SyntheticTemplate::MAP_UPDATE.is_written_as(template.text()))
                .then(|| Self::written_by(template, values))
        })
    }

    fn written_by<'e>(
        template: &ParsedTemplate,
        values: &[&'e TypedExpr],
    ) -> Vec<EmittedArgument<'e>> {
        let filled = FilledTemplate::new(template);
        (values.iter().enumerate())
            .map(|(position, value)| EmittedArgument::new(value, filled.emission_of(position)))
            .collect()
    }

    fn written_by_the_emitter<'e>(values: &[&'e TypedExpr]) -> Vec<EmittedArgument<'e>> {
        (values.iter())
            .map(|value| EmittedArgument::new(value, Emission::Certain))
            .collect()
    }

    fn template_of_variant(&self, variant: BindingId) -> Option<&'p ParsedTemplate> {
        let BindingKind::Variant(_, VariantInfo { owner, .. }) =
            self.program.bindings.get(variant).kind()
        else {
            return None;
        };
        let rust = (self.program.declarations.types().enums().get(owner)?.rust).as_ref()?;
        rust.template_clause.then_some(&*rust.template)
    }
}
