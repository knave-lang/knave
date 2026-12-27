use super::fragment::Fragment;
use super::lifted_statement_writer::LiftedStatementWriter;
use super::lifted_temporary::LiftedTemporary;
use super::tree_position::TreePosition;
use crate::types::TypedBinder;

pub struct KeptBinder {
    binder: TypedBinder,
    bound_after: TreePosition,
}

impl KeptBinder {
    pub fn new(binder: TypedBinder, bound_after: TreePosition) -> Self {
        Self {
            binder,
            bound_after,
        }
    }

    pub fn is_bound_before(&self, owner: &TreePosition) -> bool {
        self.bound_after.is_evaluated_before(owner)
    }

    pub fn declaration(self, emitter: &mut impl LiftedStatementWriter) -> Vec<Fragment> {
        let mut fragments = vec![Fragment::Newline];
        fragments.extend(self.declared().statement(emitter));
        fragments
    }

    pub fn declared(self) -> LiftedTemporary {
        LiftedTemporary::kept_binder(self.binder)
    }
}
