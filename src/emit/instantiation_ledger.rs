use rustc_hash::FxHashSet;

use super::demand::{Demand, Head, Settling};
use super::instantiation_progress::{Instantiation, InstantiationProgress};
use super::result_only_functions::ResultOnlyFunctions;
use super::waiting_locals::WaitingLocals;
use crate::core::BindingId;
use crate::source::Span;
use crate::types::{Type, TypedExpr, TypedExprKind, TypedLeaf};

pub(super) struct InstantiationLedger<'a> {
    result_only: &'a ResultOnlyFunctions,
    waiting: WaitingLocals,
    progress: InstantiationProgress,
}

impl<'a> InstantiationLedger<'a> {
    pub(super) fn new(result_only: &'a ResultOnlyFunctions) -> Self {
        Self {
            result_only,
            waiting: WaitingLocals::default(),
            progress: InstantiationProgress::default(),
        }
    }

    pub(super) fn waiting(&self) -> &WaitingLocals {
        &self.waiting
    }

    pub(super) fn derive(&mut self, local: BindingId) {
        self.waiting.derive(local);
    }

    pub(super) fn into_unsettled(self) -> FxHashSet<Span> {
        self.progress.into_unsettled()
    }

    pub(super) fn write_what_types(&mut self, expr: &TypedExpr, demand: Demand) {
        let is_leaf = matches!(expr.kind, TypedExprKind::Leaf(_));
        if demand.settling() >= Settling::Read && !is_leaf && self.waiting.are_mentioned_in(expr) {
            self.progress.read_every_waiting();
        }
    }

    pub(super) fn leaf(&mut self, leaf: &TypedLeaf, value: &TypedExpr, demand: Demand) {
        match leaf {
            TypedLeaf::Global(function) => self.function(*function, value, demand),
            TypedLeaf::Local(local) => self.local(*local, demand),
            _ => {}
        }
    }

    fn function(&mut self, function: BindingId, value: &TypedExpr, demand: Demand) {
        let Some(parameters) = self.result_only.get(function) else {
            return;
        };
        let instantiation = Instantiation {
            span: value.span,
            is_whole_type: parameters.are_the_whole_result(),
            holds_function: matches!(&value.ty, Type::Function(_, _, result) if result.holds_function()),
        };
        if Self::needs_a_known_head(instantiation, demand) {
            return self.progress.write(instantiation);
        }
        match demand.settling() {
            Settling::Settled | Settling::Linked => {}
            Settling::Waits(local) => {
                self.progress.wait(instantiation);
                self.wait(local, instantiation, demand);
            }
            Settling::Open | Settling::Read | Settling::Matched => {
                self.progress.write(instantiation)
            }
        }
    }

    fn local(&mut self, local: BindingId, demand: Demand) {
        let reads_a_type = demand.settling() >= Settling::Read || demand.head() == Head::Read;
        if reads_a_type && self.waiting.is_derived(local) {
            self.progress.read_every_waiting();
        }
        for instantiation in self.waiting.instantiations_of(local) {
            if Self::needs_a_known_head(instantiation, demand) {
                self.progress.write_if_unsettled(instantiation);
            } else {
                self.use_waiting(instantiation, demand);
            }
        }
    }

    fn use_waiting(&mut self, instantiation: Instantiation, demand: Demand) {
        match demand.settling() {
            Settling::Settled => self.progress.settle_if_open(instantiation),
            Settling::Read => self.progress.read_if_waiting(instantiation),
            Settling::Matched => self.progress.write_if_unsettled(instantiation),
            Settling::Waits(receiving) => self.wait(receiving, instantiation, demand),
            Settling::Linked | Settling::Open => {}
        }
    }

    fn wait(&mut self, local: BindingId, instantiation: Instantiation, demand: Demand) {
        let is_whole_type = match demand.head() {
            Head::Part => false,
            Head::Whole => instantiation.is_whole_type,
            Head::Opened | Head::Read => true,
        };
        let held = Instantiation {
            is_whole_type,
            ..instantiation
        };
        self.waiting.wait(local, held);
    }

    fn needs_a_known_head(instantiation: Instantiation, demand: Demand) -> bool {
        instantiation.is_whole_type && demand.head() == Head::Read
    }
}
