use super::early_release::EarlyRelease;
use super::mentioned_name::MentionedName;
use crate::emit::fragment::{Code, Fragment};
use crate::emit::plan::EmitPlan;
use crate::emit::preceded_code::PrecededCode;
use crate::emit::unnamed_closures::UnnamedClosures;
use crate::types::{TypedBinder, TypedExpr, TypedProgram};

pub struct DefinitionLets<'a> {
    program: &'a TypedProgram,
    definition: Option<&'a TypedExpr>,
    closures: UnnamedClosures<'a>,
    early_release: EarlyRelease<'a>,
}

impl<'a> DefinitionLets<'a> {
    pub fn new(program: &'a TypedProgram, plan: &'a EmitPlan<'a>) -> Self {
        Self {
            program,
            definition: None,
            closures: UnnamedClosures::new(program, plan),
            early_release: EarlyRelease::new(program, plan),
        }
    }

    pub fn within(self, definition: &'a TypedExpr) -> Self {
        Self {
            definition: Some(definition),
            closures: self.closures.within(definition),
            ..self
        }
    }

    pub fn annotated(&mut self, binder: &TypedBinder, value: &TypedExpr) -> TypedBinder {
        self.closures.annotated(binder, value)
    }

    pub fn statement(
        &self,
        (binder, value): (&TypedBinder, &TypedExpr),
        bound: PrecededCode,
        binding: &str,
    ) -> Code {
        let releases_owners = bound.has_statements()
            && self.early_release.admits(&binder.ty, value)
            && self.is_never_mentioned(binder);
        let statement = bound.bind(binding);
        Code::block(if releases_owners {
            Fragment::braced_statement(statement)
        } else {
            statement
        })
    }

    fn is_never_mentioned(&self, binder: &TypedBinder) -> bool {
        self.definition.is_some_and(|definition| {
            !MentionedName::of(binder, self.program).appears_in(definition)
        })
    }
}
