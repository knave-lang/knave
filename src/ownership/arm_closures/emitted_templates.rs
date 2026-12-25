use crate::core::{BindingId, BindingKind, ParsedTemplate, VariantInfo};
use crate::ownership::block_calls::TraitMethodCallee;
use crate::types::{ClauseChoice, SyntheticTemplate, TypedExpr, TypedProgram};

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

    pub fn read_of_call<T>(
        &self,
        callee: &TypedExpr,
        read: impl Fn(&ParsedTemplate) -> T,
    ) -> Option<T> {
        if TraitMethodCallee::method(self.program, callee).is_some() {
            return None;
        }
        (self.clauses).read_selected_template(callee, None, |template| {
            (!SyntheticTemplate::MAP_UPDATE.is_written_as(template.text())).then(|| read(template))
        })
    }

    pub fn of_variant(&self, variant: BindingId) -> Option<&'p ParsedTemplate> {
        let BindingKind::Variant(_, VariantInfo { owner, .. }) =
            self.program.bindings.get(variant).kind()
        else {
            return None;
        };
        let rust = (self.program.declarations.types().enums().get(owner)?.rust).as_ref()?;
        rust.template_clause.then_some(&*rust.template)
    }
}
