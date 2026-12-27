use rustc_hash::FxHashSet;

use super::fragment::Fragment;
use super::lifted_statement_writer::LiftedStatementWriter;
use super::lifted_statements::LiftedStatements;
use super::lifted_temporary::LiftedTemporary;

#[derive(Default)]
pub struct LiftedTemporaries {
    in_order: Vec<LiftedTemporary>,
    only_for_kept_binders: FxHashSet<usize>,
}

impl LiftedTemporaries {
    pub fn declare(&mut self, temporary: LiftedTemporary) {
        self.in_order.push(temporary);
    }

    pub fn declare_for_a_kept_binder(&mut self, temporary: LiftedTemporary) {
        self.only_for_kept_binders.insert(self.in_order.len());
        self.in_order.push(temporary);
    }

    pub fn bind_with_all_before(&mut self, temporary: LiftedTemporary) {
        self.only_for_kept_binders.clear();
        self.in_order.push(temporary);
    }

    pub fn statements(&self, writer: &mut impl LiftedStatementWriter) -> Vec<Fragment> {
        Self::written(self.in_order.iter(), writer)
    }

    pub fn enclosing_statements(
        &self,
        writer: &mut impl LiftedStatementWriter,
    ) -> LiftedStatements {
        let (enclosed, outer): (Vec<_>, Vec<_>) = (self.in_order.iter().enumerate())
            .partition(|(position, _)| self.only_for_kept_binders.contains(position));
        LiftedStatements::new(
            Self::written(outer.into_iter().map(|(_, outer)| outer), writer),
            Self::written(enclosed.into_iter().map(|(_, enclosed)| enclosed), writer),
        )
    }

    fn written<'t>(
        temporaries: impl Iterator<Item = &'t LiftedTemporary>,
        writer: &mut impl LiftedStatementWriter,
    ) -> Vec<Fragment> {
        temporaries
            .flat_map(|temporary| temporary.statement(writer))
            .collect()
    }

    pub fn is_empty(&self) -> bool {
        self.in_order.is_empty()
    }

    pub fn into_vec(self) -> Vec<LiftedTemporary> {
        self.in_order
    }

    #[cfg(test)]
    pub fn as_slice(&self) -> &[LiftedTemporary] {
        &self.in_order
    }
}
