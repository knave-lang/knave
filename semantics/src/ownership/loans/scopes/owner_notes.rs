use super::scope_notes::{BlockNote, ScopeNote};
use super::temporaries::admitted_owners::AdmittedOwners;
use super::temporaries::lasting_temporaries::LastingTemporaries;
use super::temporaries::lasting_temporary::LastingTemporary;
use crate::ownership::MatchedOwners;
use crate::ownership::loans::call_rules::call_arguments::CallArguments;
use crate::types::owners::LentLocals;
use crate::types::{PassedCall, TypedControl, TypedExpr, TypedExprKind, TypedMatch, TypedProgram};

pub struct OwnerNotes<'r> {
    program: &'r TypedProgram,
    calls: CallArguments<'r>,
}

impl<'r> OwnerNotes<'r> {
    pub fn new(program: &'r TypedProgram, calls: CallArguments<'r>) -> Self {
        Self { program, calls }
    }

    pub fn of_a_let<'e>(&self, value: &'e TypedExpr) -> Vec<ScopeNote<'e>> {
        let mut notes = self.of_its_block(value);
        if self.program.type_holds_borrow(&value.ty) {
            notes.push(ScopeNote::Bound(
                self.lent_by(value.let_block_value().unwrap_or(value)),
            ));
        }
        notes
    }

    pub fn of_a_match<'e>(&self, matched: &'e TypedMatch) -> Option<ScopeNote<'e>> {
        MatchedOwners::may_be_lent_by(self.program, matched).then(|| {
            let owners = MatchedOwners::new(self.program, self.calls.definitions());
            let admitted = AdmittedOwners::OfAMatch {
                owners: &owners,
                calls: &self.calls,
            };
            ScopeNote::Extended(LastingTemporaries::kept_by_a_match(
                self.program,
                admitted,
                &matched.value,
            ))
        })
    }

    pub fn of<'e>(&self, value: &'e TypedExpr) -> Option<ScopeNote<'e>> {
        match &value.kind {
            TypedExprKind::Control(TypedControl::Block(block)) if value.holds_written_type() => {
                (self.may_be_written_alone(value))
                    .then_some(ScopeNote::Block(block, BlockNote::Joined))
            }
            _ => PassedCall::of(value)
                .filter(|call| self.calls.may_be_bound_by(call.callee))
                .map(|_| ScopeNote::Lasting(self.lent_by(value))),
        }
    }

    fn may_be_written_alone(&self, block: &TypedExpr) -> bool {
        (block.let_block_value())
            .and_then(PassedCall::of)
            .is_some_and(|call| self.calls.may_fix_the_result_type_of(call.callee))
    }

    fn lent_by<'e>(&self, value: &'e TypedExpr) -> Vec<LastingTemporary<'e>> {
        LastingTemporaries::lent_by(self.program, value)
    }

    fn of_its_block<'e>(&self, value: &'e TypedExpr) -> Vec<ScopeNote<'e>> {
        let TypedExprKind::Control(TypedControl::Block(block)) = &value.kind else {
            return Vec::new();
        };
        match value.let_block_value() {
            Some(inner) if !value.holds_written_type() => {
                let mut notes = self.of_its_block(inner);
                notes.push(ScopeNote::Block(block, BlockNote::JoinedToALet));
                notes
            }
            _ if self.program.type_holds_borrow(&value.ty) => {
                vec![ScopeNote::Block(
                    block,
                    BlockNote::Lent(LentLocals::of(self.program, block)),
                )]
            }
            _ => Vec::new(),
        }
    }
}
