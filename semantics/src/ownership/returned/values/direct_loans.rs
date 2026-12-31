use super::computed_values::ComputedValues;
use super::running_definitions::RunningDefinitions;
use crate::ownership::returned::flows::BorrowPath;
use crate::types::{DefinitionTable, TypedExpr, TypedExprKind, TypedProgram};

pub struct DirectLoans<'p> {
    program: &'p TypedProgram,
    computed: ComputedValues<'p, RunningDefinitions<'p>>,
    path: BorrowPath<'p>,
}

impl<'p> DirectLoans<'p> {
    pub fn new(program: &'p TypedProgram, definitions: &'p DefinitionTable<'p>) -> Self {
        Self {
            program,
            computed: ComputedValues::new(program, RunningDefinitions::new(definitions)),
            path: BorrowPath::new(program),
        }
    }

    pub fn may_reach(&self, value: &TypedExpr) -> bool {
        self.program.type_holds_borrow(&value.ty)
    }

    pub fn dangle_from(&self, lent: &TypedExpr) -> bool {
        !self.path.may_hold_a_borrow(&lent.ty) && self.computed.include(lent)
    }

    pub fn dangle_from_the_holder(&self, holder: &TypedExpr) -> bool {
        self.may_reach(holder)
            && (matches!(holder.kind, TypedExprKind::Control(_)) || self.computed.include(holder))
    }
}
