use crate::core::{BindingId, BindingKind, ParsedTemplate, TemplateCode, VariantInfo};
use crate::ownership::block_calls::TraitMethodCallee;
use crate::ownership::regions::UserRust;
use crate::types::{ClauseChoice, PassedCall, SyntheticTemplate, TypedExpr, TypedProgram};

pub struct EmittedTemplates<'p> {
    program: &'p TypedProgram,
    clauses: ClauseChoice<'p>,
    user_rust: UserRust<'p>,
}

impl<'p> EmittedTemplates<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            clauses: ClauseChoice::new(program),
            user_rust: UserRust::of(program),
        }
    }

    pub fn surely_emitted_arguments<'e>(&self, call: PassedCall<'e>) -> Vec<Option<&'e TypedExpr>> {
        let values = call.arguments.iter().map(|argument| &argument.value);
        if TraitMethodCallee::method(self.program, call.callee).is_some() {
            return values.map(Some).collect();
        }
        if self.user_rust.implements(call.callee) {
            return values.map(|_| None).collect();
        }
        (self.clauses)
            .read_selected_template(call.callee, None, |template| {
                (!SyntheticTemplate::MAP_UPDATE.is_written_as(template.text()))
                    .then(|| Self::surely_written(template, values.clone()))
            })
            .unwrap_or_else(|| values.map(Some).collect())
    }

    pub fn surely_emitted_payloads<'e>(
        &self,
        variant: BindingId,
        payloads: &'e [TypedExpr],
    ) -> Vec<Option<&'e TypedExpr>> {
        let BindingKind::Variant(_, VariantInfo { owner, .. }) =
            self.program.bindings.get(variant).kind()
        else {
            return Vec::new();
        };
        match self.template_of_enum(owner) {
            Some(_) if self.user_rust.names_type(owner) => vec![None; payloads.len()],
            Some(template) => Self::surely_written(template, payloads.iter()),
            None => payloads.iter().map(Some).collect(),
        }
    }

    fn surely_written<'e>(
        template: &ParsedTemplate,
        values: impl Iterator<Item = &'e TypedExpr>,
    ) -> Vec<Option<&'e TypedExpr>> {
        let code = TemplateCode::of(template);
        (values.enumerate())
            .map(|(position, value)| code.surely_writes(position).then_some(value))
            .collect()
    }

    fn template_of_enum(&self, owner: BindingId) -> Option<&'p ParsedTemplate> {
        let rust = (self.program.declarations.types().enums().get(owner)?.rust).as_ref()?;
        rust.template_clause.then_some(&*rust.template)
    }
}
