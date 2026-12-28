use std::cell::OnceCell;

use super::callee_signatures::CalleeSignatures;
use super::local_facts::LocalFacts;
use super::plan::EmitPlan;
use crate::types::owners::{CopiedBorrows, HeldBorrows, PlainDrop};
use crate::types::{Type, TypedExpr, TypedProgram};

pub struct OwnerRules<'p> {
    program: &'p TypedProgram,
    plan: &'p EmitPlan<'p>,
    plain_drop: OnceCell<PlainDrop<'p>>,
    held_borrows: OnceCell<HeldBorrows<'p>>,
    locals: LocalFacts<'p>,
    signatures: CalleeSignatures<'p>,
}

impl<'p> OwnerRules<'p> {
    pub fn new(
        program: &'p TypedProgram,
        plan: &'p EmitPlan<'p>,
        definition: &'p TypedExpr,
    ) -> Self {
        Self {
            program,
            plan,
            plain_drop: OnceCell::new(),
            held_borrows: OnceCell::new(),
            locals: LocalFacts::new(program, plan, definition),
            signatures: CalleeSignatures::new(program, plan),
        }
    }

    pub fn program(&self) -> &'p TypedProgram {
        self.program
    }

    pub fn plan(&self) -> &'p EmitPlan<'p> {
        self.plan
    }

    pub fn drops_plainly(&self, ty: &Type) -> bool {
        self.plain_drop
            .get_or_init(|| PlainDrop::new(self.program))
            .is_plain(ty)
    }

    pub fn held_borrows(&self) -> &HeldBorrows<'p> {
        self.held_borrows
            .get_or_init(|| HeldBorrows::new(self.program))
    }

    pub fn locals(&self) -> &LocalFacts<'p> {
        &self.locals
    }

    pub fn signatures(&self) -> &CalleeSignatures<'p> {
        &self.signatures
    }
}

impl CopiedBorrows for OwnerRules<'_> {
    fn may_copy_a_borrow(&self, copied: &Type) -> bool {
        self.held_borrows().may_copy_a_borrow(copied)
    }
}
