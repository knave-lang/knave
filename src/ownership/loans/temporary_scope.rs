use super::control_flow_graph::ControlFlowGraph;
use super::holdings::Holdings;
use super::loan_id::LoanId;
use super::loan_table::LoanTable;
use super::outlived_loans::OutlivedLoans;
use super::point_id::PointId;
use super::stored_holdings::StoredHoldings;
use super::temporary_drop::TemporaryDrop;
use super::walked::Walked;

#[derive(Clone, Copy, Default)]
pub struct ScopeStart(usize);

pub struct TemporaryScope<'b> {
    graph: &'b mut ControlFlowGraph,
    loans: &'b LoanTable,
    outlived: &'b mut OutlivedLoans,
}

impl<'b> TemporaryScope<'b> {
    pub fn new(
        graph: &'b mut ControlFlowGraph,
        loans: &'b LoanTable,
        outlived: &'b mut OutlivedLoans,
    ) -> Self {
        Self {
            graph,
            loans,
            outlived,
        }
    }

    pub fn start(&self) -> ScopeStart {
        ScopeStart(self.loans.temporaries().len())
    }

    pub fn end(&mut self, start: ScopeStart, at: PointId) -> PointId {
        let built = &self.loans.temporaries()[start.0..];
        if built.is_empty() {
            return at;
        }
        let point = self.graph.join(&[at]);
        let drops = built
            .iter()
            .map(|loan| TemporaryDrop { loan: *loan, point });
        self.outlived.drops.extend(drops);
        point
    }

    pub fn end_yielding(&mut self, start: ScopeStart, value: Walked) -> Walked {
        let point = self.end(start, value.end);
        if point != value.end {
            self.graph.receive(point, Self::loans_of(&value.held));
        }
        Walked::holding(point, value.held)
    }

    pub fn store(&mut self, stored: StoredHoldings) {
        self.outlived.stored.push(stored);
    }

    fn loans_of(held: &Holdings) -> impl Iterator<Item = LoanId> + '_ {
        held.loans().map(|(_, loan)| loan)
    }
}
