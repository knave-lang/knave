use std::cell::OnceCell;

use super::local_reads::LocalReads;
use super::plan::EmitPlan;
use crate::core::BindingId;
use crate::ownership::DefinitionLocals;
use crate::types::owners::{ChangingClosures, LaterUses};
use crate::types::{TypedExpr, TypedProgram};

pub struct LocalFacts<'p> {
    program: &'p TypedProgram,
    definition: &'p TypedExpr,
    definition_locals: OnceCell<DefinitionLocals<'p>>,
    later_uses: OnceCell<LaterUses>,
    changing_closures: OnceCell<ChangingClosures>,
    reads: LocalReads<'p>,
}

impl<'p> LocalFacts<'p> {
    pub fn new(
        program: &'p TypedProgram,
        plan: &'p EmitPlan<'p>,
        definition: &'p TypedExpr,
    ) -> Self {
        Self {
            program,
            definition,
            definition_locals: OnceCell::new(),
            later_uses: OnceCell::new(),
            changing_closures: OnceCell::new(),
            reads: LocalReads::new(program, plan, definition),
        }
    }

    pub fn definition(&self) -> &'p TypedExpr {
        self.definition
    }

    pub fn definition_locals(&self) -> &DefinitionLocals<'p> {
        (self.definition_locals).get_or_init(|| DefinitionLocals::of(self.program, self.definition))
    }

    pub fn reads(&self) -> &LocalReads<'p> {
        &self.reads
    }

    pub fn is_used_after(&self, local: BindingId, code: &TypedExpr) -> bool {
        (self.later_uses)
            .get_or_init(|| LaterUses::of(self.definition))
            .is_used_after(local, code)
    }

    pub fn may_be_a_changing_closure(&self, local: BindingId) -> bool {
        (self.changing_closures)
            .get_or_init(|| ChangingClosures::of(self.definition))
            .may_be(local)
    }
}
