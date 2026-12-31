use super::early_release::EarlyRelease;
use crate::emit::fragment::{Code, Fragment};
use crate::emit::plan::EmitPlan;
use crate::emit::template::PrecededCode;
use crate::emit::unnamed_closures::UnnamedClosures;
use crate::types::{TypedBinder, TypedExpr, TypedProgram};

pub struct DefinitionLets<'a> {
    program: &'a TypedProgram,
    plan: &'a EmitPlan<'a>,
    closures: UnnamedClosures<'a>,
    early_release: Option<EarlyRelease<'a>>,
}

impl<'a> DefinitionLets<'a> {
    pub fn new(program: &'a TypedProgram, plan: &'a EmitPlan<'a>) -> Self {
        Self {
            program,
            plan,
            closures: UnnamedClosures::new(program, plan),
            early_release: None,
        }
    }

    pub fn within(self, definition: &'a TypedExpr) -> Self {
        Self {
            closures: self.closures.within(definition),
            early_release: Some(EarlyRelease::new(definition, self.program, self.plan)),
            ..self
        }
    }

    pub fn annotated(&mut self, binder: &TypedBinder, value: &TypedExpr) -> TypedBinder {
        self.closures.annotated(binder, value)
    }

    pub fn shared(&mut self, binder: &TypedBinder) -> TypedBinder {
        self.closures.shared(binder)
    }

    pub fn statement(
        &self,
        (binder, value): (&TypedBinder, &TypedExpr),
        bound: PrecededCode,
        binding: &str,
    ) -> Code {
        let releases_owners = bound.has_statements()
            && (self.early_release.as_ref()).is_some_and(|release| release.admits(binder, value));
        let statement = bound.bind(binding);
        Code::block(if releases_owners {
            Fragment::braced_statement(statement)
        } else {
            statement
        })
    }
}
