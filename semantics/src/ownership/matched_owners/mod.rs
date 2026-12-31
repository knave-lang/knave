use std::cell::OnceCell;

use self::runtime_values::RuntimeValues;
use self::statement_drops::StatementDrops;
use crate::types::{DefinitionTable, TypedExpr, TypedExprKind, TypedMatch, TypedProgram};

mod cancelled_negation;
mod runtime_values;
mod statement_drops;

pub use cancelled_negation::CancelledNegation;

pub struct MatchedOwners<'p> {
    program: &'p TypedProgram,
    definitions: &'p DefinitionTable<'p>,
    values: OnceCell<RuntimeValues<'p>>,
    drops: OnceCell<StatementDrops<'p>>,
}

impl<'p> MatchedOwners<'p> {
    pub fn new(program: &'p TypedProgram, definitions: &'p DefinitionTable<'p>) -> Self {
        Self {
            program,
            definitions,
            values: OnceCell::new(),
            drops: OnceCell::new(),
        }
    }

    pub fn may_be_lent_by(program: &TypedProgram, matched: &TypedMatch) -> bool {
        !matches!(matched.value.kind, TypedExprKind::Leaf(_))
            && (matched.arms.iter())
                .flat_map(|arm| arm.pattern.binders())
                .any(|binder| program.type_holds_borrow(&binder.ty))
    }

    pub fn include(&self, temporary: &TypedExpr) -> bool {
        !self.program.type_holds_borrow(&temporary.ty)
            && !self.drops().may_have_an_effect_within(temporary)
            && self.values().include_temporary(temporary)
    }

    pub fn are_computed_for(&self, borrowed: &TypedExpr) -> bool {
        self.values().include_temporary(borrowed)
    }

    fn values(&self) -> &RuntimeValues<'p> {
        (self.values).get_or_init(|| RuntimeValues::new(self.program, self.definitions))
    }

    fn drops(&self) -> &StatementDrops<'p> {
        self.drops.get_or_init(|| StatementDrops::new(self.program))
    }
}
