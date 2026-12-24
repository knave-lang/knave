use rustc_hash::FxHashSet;

use super::argument_demands::ArgumentDemands;
use super::declared_payloads::DeclaredPayloads;
use super::demand::{Demand, Settling};
use super::fixity_judge::FixityJudge;
use super::generic_callees::GenericCallees;
use super::instantiation_ledger::InstantiationLedger;
use super::let_annotation::LetAnnotation;
use super::open_literals::OpenLiterals;
use super::result_only_functions::ResultOnlyFunctions;
use super::type_context::TypeContext;
use crate::core::BindingId;
use crate::source::Span;
use crate::types::{
    Borrow, Collection, FieldOrder, PassedCall, TypedArgument, TypedBinder, TypedBlock,
    TypedBodyItem, TypedControl, TypedExpr, TypedExprKind, TypedLeaf, TypedMatch, TypedProgram,
    TypedStructExpr,
};

#[derive(Default)]
pub(super) struct OpenInstantiations {
    spans: FxHashSet<Span>,
}

impl OpenInstantiations {
    pub(super) fn of(
        callees: &GenericCallees,
        open_literals: &OpenLiterals,
        value: &TypedExpr,
    ) -> Self {
        let result_only = callees.result_only();
        if result_only.is_empty() {
            return Self::default();
        }
        let mut search = OpenInstantiationSearch {
            program: callees.program(),
            callees,
            result_only,
            judge: FixityJudge::new(callees, open_literals),
            ledger: InstantiationLedger::new(callees.program(), result_only),
        };
        search.expr(value, Demand::SETTLED);
        Self {
            spans: search.ledger.into_unsettled(),
        }
    }

    pub(super) fn contains(&self, function: Span) -> bool {
        self.spans.contains(&function)
    }
}

struct OpenInstantiationSearch<'a> {
    program: &'a TypedProgram,
    callees: &'a GenericCallees<'a>,
    result_only: &'a ResultOnlyFunctions,
    judge: FixityJudge<'a>,
    ledger: InstantiationLedger<'a>,
}

impl OpenInstantiationSearch<'_> {
    fn expr(&mut self, expr: &TypedExpr, demand: Demand) {
        self.ledger.write_what_types(expr, demand);
        match &expr.kind {
            TypedExprKind::Leaf(leaf) => self.ledger.leaf(leaf, expr, demand),
            TypedExprKind::Fn(lambda) => self.block(&lambda.body, demand),
            TypedExprKind::Control(control) => self.control(control, demand),
            TypedExprKind::Recur(arguments) => self.recursion(arguments),
            _ => self.wrapper(expr, demand),
        }
    }

    fn recursion(&mut self, arguments: &[TypedArgument]) {
        for argument in arguments {
            self.argument(argument, Demand::SETTLED);
        }
    }

    fn wrapper(&mut self, expr: &TypedExpr, demand: Demand) {
        match &expr.kind {
            TypedExprKind::Borrow(_, value) => self.expr(value, demand.behind_a_borrow()),
            TypedExprKind::Deref(value) => self.expr(value, demand.with_known_head()),
            TypedExprKind::Try { value, .. } => self.tried(value, demand),
            TypedExprKind::TraitObject(value, _) => self.expr(value, Demand::READ),
            _ => self.composition(expr, demand),
        }
    }

    fn composition(&mut self, expr: &TypedExpr, demand: Demand) {
        match &expr.kind {
            TypedExprKind::Struct(structure) => self.structure(structure, demand),
            TypedExprKind::Variant(binding, payloads, order) => {
                self.variant(*binding, (payloads, order), demand)
            }
            TypedExprKind::Assoc(value, keys, item) => {
                self.association(value, (keys, item), demand)
            }
            _ => {
                if let Some(call) = PassedCall::of(expr) {
                    self.call(&call, demand);
                }
            }
        }
    }

    fn tried(&mut self, value: &TypedExpr, demand: Demand) {
        let leaves_error_open = match &value.kind {
            TypedExprKind::Call(callee, _) => match callee.kind {
                TypedExprKind::Leaf(TypedLeaf::Global(function)) => {
                    (self.result_only.get(function))
                        .is_some_and(|parameters| parameters.reach_past_the_first_argument())
                }
                _ => false,
            },
            _ => false,
        };
        if leaves_error_open {
            self.expr(value, Demand::READ);
        } else {
            self.expr(value, demand.with_known_head());
        }
    }

    fn association(
        &mut self,
        value: &TypedExpr,
        (keys, item): (&[TypedExpr], &TypedExpr),
        demand: Demand,
    ) {
        let rust_types = self.program.declarations.types().rust_types();
        let is_map =
            Collection::of(&value.ty, rust_types).is_some_and(|collection| collection.is_map());
        self.expr(value, demand.with_known_head());
        let stored = self.demands().of_stored(value, demand);
        for key in keys {
            self.expr(key, if is_map { stored } else { Demand::READ });
        }
        self.expr(item, stored);
    }

    fn call(&mut self, call: &PassedCall, demand: Demand) {
        let PassedCall { callee, arguments } = *call;
        let demands = self.demands().of_arguments(call, demand);
        self.expr(callee, demand);
        for (argument, demand) in arguments.iter().zip(demands) {
            self.argument(argument, demand);
        }
    }

    fn argument(&mut self, argument: &TypedArgument, demand: Demand) {
        let demand = match argument.borrow {
            Borrow::Shared | Borrow::Mutable => demand.behind_a_borrow(),
            Borrow::Deref(_) | Borrow::Collapse(_) | Borrow::Pending(_) => demand.with_known_head(),
            Borrow::None | Borrow::Passthrough | Borrow::Reborrow => demand,
        };
        self.expr(&argument.value, demand);
    }

    fn control(&mut self, control: &TypedControl, demand: Demand) {
        match control {
            TypedControl::Block(block) => self.block(block, demand),
            TypedControl::If(test, then, otherwise) => {
                self.expr(test, Demand::SETTLED);
                let branches = [then.as_ref(), otherwise.as_ref()];
                let demands = self.demands().of_branches(&branches, demand);
                for (branch, demand) in branches.into_iter().zip(demands) {
                    self.expr(branch, demand);
                }
            }
            TypedControl::Match(matched) => self.matching(matched, demand),
        }
    }

    fn matching(&mut self, matched: &TypedMatch, demand: Demand) {
        self.expr(&matched.value, Demand::READ);
        let tails: Vec<&TypedExpr> = (matched.arms.iter())
            .filter_map(|arm| arm.body.tail())
            .collect();
        let mut demands = self.demands().of_branches(&tails, demand).into_iter();
        for arm in &matched.arms {
            let demand = arm.body.tail().and_then(|_| demands.next());
            self.block(&arm.body, demand.unwrap_or(Demand::SETTLED));
        }
    }

    fn block(&mut self, block: &TypedBlock, demand: Demand) {
        let tail = block.items.len().saturating_sub(1);
        for (position, item) in block.items.iter().enumerate() {
            match item {
                TypedBodyItem::Let(binder, value) => self.binding(binder, value),
                TypedBodyItem::Expr(value) if position == tail => self.expr(value, demand),
                TypedBodyItem::Expr(value) => self.expr(value, Demand::OPEN),
            }
        }
    }

    fn binding(&mut self, binder: &TypedBinder, value: &TypedExpr) {
        if LetAnnotation::new(self.program).context(binder) == TypeContext::Known {
            return self.expr(value, Demand::SETTLED);
        }
        let is_derived = self.ledger.waiting().are_mentioned_in(value);
        self.expr(value, Demand::of(Settling::Waits(binder.binding)));
        if is_derived {
            self.ledger.derive(binder.binding);
        }
    }

    fn structure(&mut self, structure: &TypedStructExpr, demand: Demand) {
        match structure {
            TypedStructExpr::New(binding, fields) => {
                let declared = DeclaredPayloads::of_struct(self.program, *binding, fields);
                let values: Vec<&TypedExpr> = fields.iter().map(|(_, value)| value).collect();
                self.payloads(&declared, &values, demand);
            }
            TypedStructExpr::Update(_, base, fields) => {
                self.expr(base, demand);
                for (_, value) in fields {
                    self.expr(value, Demand::SETTLED);
                }
            }
            TypedStructExpr::Field(owner, _) => self.expr(owner, Demand::OPEN.with_known_head()),
        }
    }

    fn variant(
        &mut self,
        binding: BindingId,
        (payloads, order): (&[TypedExpr], &FieldOrder),
        demand: Demand,
    ) {
        let declared = DeclaredPayloads::of_variant(self.program, binding);
        self.payloads(&declared, &order.in_field_order(payloads), demand);
    }

    fn payloads(&mut self, declared: &DeclaredPayloads, values: &[&TypedExpr], demand: Demand) {
        let demands = self.demands().of_payloads(declared, values, demand);
        for (value, demand) in values.iter().zip(demands) {
            self.expr(value, demand);
        }
    }

    fn demands(&self) -> ArgumentDemands<'_> {
        ArgumentDemands::new(self.callees, &self.judge, self.ledger.waiting())
    }
}
