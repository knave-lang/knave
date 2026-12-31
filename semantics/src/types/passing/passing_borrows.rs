use super::passing_tables::PassingTables;
use crate::types::deferred_decisions::DeferredDecisions;
use crate::types::locals::Locals;
use crate::types::unification::Unifier;

pub(in crate::types) struct PassingBorrows<'a> {
    pub(in crate::types) tables: PassingTables<'a>,
    pub(in crate::types) unifier: &'a mut Unifier,
    pub(in crate::types) deferred: &'a mut DeferredDecisions,
    pub(in crate::types) locals: &'a mut Locals,
}
