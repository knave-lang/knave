use std::cell::OnceCell;

use super::early_release::EarlyRelease;
use super::mentions::Mentions;
use crate::emit::fragment::{Code, Fragment};
use crate::emit::plan::EmitPlan;
use crate::emit::template::PrecededCode;
use crate::emit::unnamed_closures::UnnamedClosures;
use crate::types::{TypedBinder, TypedExpr, TypedProgram};

pub struct DefinitionLets<'a> {
    program: &'a TypedProgram,
    plan: &'a EmitPlan<'a>,
    definition: Option<&'a TypedExpr>,
    mentions: OnceCell<Mentions<'a>>,
    closures: UnnamedClosures<'a>,
    early_release: EarlyRelease<'a>,
}

impl<'a> DefinitionLets<'a> {
    pub fn new(program: &'a TypedProgram, plan: &'a EmitPlan<'a>) -> Self {
        Self {
            program,
            plan,
            definition: None,
            mentions: OnceCell::new(),
            closures: UnnamedClosures::new(program, plan),
            early_release: EarlyRelease::new(program, plan),
        }
    }

    pub fn within(self, definition: &'a TypedExpr) -> Self {
        Self {
            definition: Some(definition),
            mentions: OnceCell::new(),
            closures: self.closures.within(definition),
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
        let name = self.program.bindings.get(binder.binding).name();
        self.definition.is_some_and(|definition| {
            let mentions = (self.mentions).get_or_init(|| Mentions::within(definition, self.plan));
            !mentions.include(binder.binding, name)
        })
    }
}
