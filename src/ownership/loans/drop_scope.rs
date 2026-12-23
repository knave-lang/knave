use super::control_flow_graph::ControlFlowGraph;
use super::loan_id::LoanId;
use super::loan_place::{LoanPlace, RootTie};
use super::loan_rules::LoanRules;
use super::loan_table::LoanTable;
use super::outlived_loans::OutlivedLoans;
use super::point_id::PointId;
use super::scope_end::{DroppedLoan, DroppedOwner, LocalOwner, ScopeEnd, Yielding};
use super::walked::Walked;
use crate::core::BindingId;
use crate::source::Span;
use crate::types::TypedBinder;

#[derive(Clone, Copy, Default)]
pub struct ScopeStart {
    temporaries: usize,
    loans: usize,
    locals: usize,
    pub ends: usize,
}

pub struct ScopeLocal {
    owner: LocalOwner,
    holds_a_borrow: bool,
}

impl ScopeLocal {
    pub fn of(binder: &TypedBinder, rules: &LoanRules<'_>) -> Self {
        Self {
            owner: LocalOwner {
                binding: binder.binding,
                named_at: binder.span,
                built_at: None,
                may_be_read_past: false,
            },
            holds_a_borrow: rules.borrow_holding_types().include(&binder.ty),
        }
    }

    pub fn built_at(mut self, span: Span) -> Self {
        self.owner.built_at = Some(span);
        self
    }

    fn may_be_read_past_by(&self, place: &LoanPlace) -> bool {
        self.holds_a_borrow && place.tie() == RootTie::Lent
    }

    fn is_lent_by(&self, place: &LoanPlace) -> bool {
        self.owner.binding == place.root()
            && match place.tie() {
                RootTie::Outlives => false,
                RootTie::Lent | RootTie::Captured => true,
            }
    }
}

pub struct DropScope<'b> {
    graph: &'b mut ControlFlowGraph,
    loans: &'b LoanTable,
    locals: &'b mut Vec<ScopeLocal>,
    outlived: &'b mut OutlivedLoans,
}

pub struct ScopeParts<'b> {
    pub graph: &'b mut ControlFlowGraph,
    pub loans: &'b LoanTable,
    pub locals: &'b mut Vec<ScopeLocal>,
    pub outlived: &'b mut OutlivedLoans,
}

impl<'b> DropScope<'b> {
    pub fn new(parts: ScopeParts<'b>) -> Self {
        Self {
            graph: parts.graph,
            loans: parts.loans,
            locals: parts.locals,
            outlived: parts.outlived,
        }
    }

    pub fn start(&self) -> ScopeStart {
        ScopeStart {
            temporaries: self.loans.temporaries().len(),
            loans: self.loans.len(),
            locals: self.locals.len(),
            ends: self.outlived.ends.len(),
        }
    }

    pub fn declare(&mut self, local: ScopeLocal) {
        self.locals.push(local);
    }

    pub fn end(&mut self, start: ScopeStart, at: PointId) -> PointId {
        let point = self.drop_since(start, at, &[]);
        self.locals.truncate(start.locals);
        point
    }

    pub fn end_yielding(
        &mut self,
        start: ScopeStart,
        value: Walked,
        yielding: Yielding<'_>,
    ) -> Walked {
        let point = self.end(start, value.end);
        if point != value.end
            && let Some(end) = self.outlived.ends.last_mut()
        {
            end.yielded = yielding.value(&value.held);
        }
        Walked::holding(point, value.held)
    }

    pub fn repeat(&mut self, start: ScopeStart, at: PointId, kept: &[BindingId]) -> PointId {
        self.drop_since(start, at, kept)
    }

    pub fn outlived(&mut self) -> &mut OutlivedLoans {
        self.outlived
    }

    fn drop_since(&mut self, start: ScopeStart, at: PointId, kept: &[BindingId]) -> PointId {
        let mut dropped = self.temporaries_since(start);
        dropped.extend(self.lent_locals_since(start, kept));
        if dropped.is_empty() {
            return at;
        }
        let point = self.graph.join(&[at]);
        self.outlived.ends.push(ScopeEnd {
            point,
            dropped,
            yielded: None,
        });
        point
    }

    fn temporaries_since(&self, start: ScopeStart) -> Vec<DroppedLoan> {
        (self.loans.temporaries()[start.temporaries..].iter())
            .filter_map(|loan| {
                let built = self.loans.loan(*loan).temporary()?.built;
                Some(DroppedLoan {
                    loan: *loan,
                    value: DroppedOwner::Temporary(built),
                })
            })
            .collect()
    }

    fn lent_locals_since(&self, start: ScopeStart, kept: &[BindingId]) -> Vec<DroppedLoan> {
        let locals = &self.locals[start.locals..];
        if locals.is_empty() {
            return Vec::new();
        }
        (start.loans..self.loans.len())
            .filter_map(|index| {
                let loan = LoanId::new(index);
                let place = self.loans.loan(loan).lending()?.lent().place();
                let local = locals.iter().find(|local| local.is_lent_by(place))?;
                (!kept.contains(&local.owner.binding)).then_some(DroppedLoan {
                    loan,
                    value: DroppedOwner::Local(LocalOwner {
                        may_be_read_past: local.may_be_read_past_by(place),
                        ..local.owner
                    }),
                })
            })
            .collect()
    }
}
