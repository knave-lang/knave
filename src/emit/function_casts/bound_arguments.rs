use std::cell::OnceCell;

use crate::core::RustTemplate;
use crate::emit::called_templates::CalledTemplates;
use crate::emit::plan::EmitPlan;
use crate::emit::template::ArgumentRole;
use crate::ownership::{CallForm, ConflictingArguments, DefinitionLocals};
use crate::types::{PassedCall, TypedArgument, TypedExpr, TypedProgram};

pub(super) struct BoundArguments<'a> {
    program: &'a TypedProgram,
    plan: &'a EmitPlan<'a>,
    definition: &'a TypedExpr,
    locals: OnceCell<DefinitionLocals<'a>>,
}

impl<'a> BoundArguments<'a> {
    pub(super) fn new(
        program: &'a TypedProgram,
        plan: &'a EmitPlan<'a>,
        definition: &'a TypedExpr,
    ) -> Self {
        Self {
            program,
            plan,
            definition,
            locals: OnceCell::new(),
        }
    }

    pub(super) fn contain(&self, call: PassedCall<'_>, position: usize) -> bool {
        let templates = CalledTemplates::new(self.program, self.plan);
        match self.locals().call_form(call, |callee| templates.of(callee)) {
            CallForm::Template(template) => self.binds_each_argument(&template, call.arguments),
            CallForm::BlockOfArguments { last } => {
                ConflictingArguments::of(call).binds_in_a_block(position, last)
            }
            _ => false,
        }
    }

    fn locals(&self) -> &DefinitionLocals<'a> {
        self.locals
            .get_or_init(|| DefinitionLocals::of(self.program, self.definition))
    }

    fn binds_each_argument(&self, template: &RustTemplate, arguments: &[TypedArgument]) -> bool {
        let template = self.plan.templates().template(&template.template);
        let mut_places: Vec<bool> = (arguments.iter().enumerate())
            .map(|(position, argument)| template.role_of(position, argument))
            .map(|role| role == ArgumentRole::MutPlace)
            .collect();
        template.binds_arguments(&mut_places)
    }
}
