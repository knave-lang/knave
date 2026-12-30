use super::arm_exits::ArmExits;
use super::body_record::BodyRecord;
use super::control_flow_graph::ControlFlowGraph;
use super::finished_body::FinishedBody;
use super::lender::Lender;
use super::loan_table::LoanTable;
use super::loop_heads::LoopHeads;
use super::loop_scope::LoopScope;
use super::losses::Losses;
use super::mut_lending::PossibleMutLoans;
use super::point_id::PointId;
use super::points::BindingPoints;
use super::value_regions::ValueRegions;

#[derive(Default)]
pub struct BodyBuilder<'w> {
    graph: ControlFlowGraph,
    loans: LoanTable,
    regions: ValueRegions,
    loops: LoopHeads<'w>,
    losses: Losses<'w>,
    arms: ArmExits<'w>,
}

impl<'w> BodyBuilder<'w> {
    pub fn join(&mut self, before: &[PointId]) -> PointId {
        self.graph.join(before)
    }

    pub fn bindings(&mut self) -> BindingPoints<'_, 'w> {
        BindingPoints::new(&mut self.graph, &mut self.regions, &mut self.losses)
    }

    pub fn lender(&mut self, point: PointId) -> Lender<'_> {
        let loans = (&mut self.loans, &mut self.losses.awaited);
        Lender::new(&mut self.graph, loans, point)
    }

    pub fn loops(&mut self) -> LoopScope<'_, 'w> {
        LoopScope::new(&mut self.graph, &mut self.loops)
    }

    pub fn possible_mut_loans(&self) -> PossibleMutLoans<'_, 'w> {
        PossibleMutLoans::new(self.loans.roots_lent_as_mut(), &self.loops)
    }

    pub fn losses(&mut self) -> &mut Losses<'w> {
        &mut self.losses
    }

    pub fn arms(&mut self) -> &mut ArmExits<'w> {
        &mut self.arms
    }
}

impl<'w> From<BodyBuilder<'w>> for FinishedBody<'w> {
    fn from(mut built: BodyBuilder<'w>) -> Self {
        let regions = built.regions.resolved();
        (built.losses.awaited).pass_over_each_wait(&mut built.loans, &regions);
        let record = BodyRecord {
            outlived: built.arms.outlived_binders(&regions, &built.loans),
            loans: built.loans,
            regions,
            ..BodyRecord::default()
        };
        Self::new(built.graph, record, built.losses)
    }
}

#[cfg(test)]
mod tests {
    use super::BodyBuilder;
    use crate::ownership::loans::point_id::PointId;

    #[test]
    fn a_loop_is_the_innermost_from_its_entry_until_it_is_left() {
        let mut builder = BodyBuilder::default();
        let head = builder.join(&[PointId::ENTRY]);
        assert!(builder.loops().innermost_parameters().is_none());
        builder.loops().enter(head, &[]);
        assert_eq!(
            builder.loops().innermost_parameters().map(<[_]>::len),
            Some(0)
        );
        builder.loops().leave();
        assert!(builder.loops().innermost_parameters().is_none());
    }
}
