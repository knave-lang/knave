use rustc_hash::FxHashSet;

use super::changed_owner::ChangedOwner;
use super::field_changes::FieldChanges;
use super::field_reader::FieldReader;
use super::held_loans::HeldLoans;
use super::lent_loans::LentLoans;
use super::loan_spread::LoanSpread;
use super::loan_types::LoanTypes;
use crate::core::{BindingId, ReferenceKind};
use crate::types::call_order::ChangedArguments;
use crate::types::passing::PassedCall;
use crate::types::typed::{
    TypedArgument, TypedBlock, TypedBodyItem, TypedControl, TypedExpr, TypedExprKind, TypedLambda,
    TypedLeaf, TypedMatch, TypedProgram,
};

type Holders = FxHashSet<BindingId>;

pub(in crate::types) struct OverlappingLoans<'p> {
    program: &'p TypedProgram,
    reader: &'p FieldReader,
}

impl<'p> OverlappingLoans<'p> {
    pub(in crate::types) fn new(program: &'p TypedProgram, reader: &'p FieldReader) -> Self {
        Self { program, reader }
    }

    pub(in crate::types) fn within(&self, value: &TypedExpr) -> bool {
        let modes = &self.program.ownership.parameter_modes;
        let changes = || FieldChanges::new(self.reader, modes);
        let roots = changes().changed_roots(value);
        roots.into_iter().any(|root| {
            let owner = ChangedOwner::new(changes(), root);
            let loans = LiveLoans {
                program: self.program,
                held: LoanSpread::new(
                    LoanTypes::new(self.program),
                    &owner,
                    ChangedArguments::new(modes),
                )
                .through(value),
                owner: &owner,
            };
            loans.overlap_in(value, &Holders::default())
        })
    }
}

struct SplitArguments<'e> {
    changed: Vec<usize>,
    read_first: Vec<&'e TypedArgument>,
}

impl<'e> SplitArguments<'e> {
    fn of(call: PassedCall<'e>, owner: &ChangedOwner) -> Self {
        let changed = owner.arguments_lending_a_change(call);
        let read_first = (call.arguments.iter().enumerate())
            .filter(|(position, _)| !changed.contains(position))
            .map(|(_, argument)| argument)
            .collect();
        Self {
            changed,
            read_first,
        }
    }

    fn values_read_first(&self) -> Vec<&'e TypedExpr> {
        self.read_first.iter().map(|read| &read.value).collect()
    }
}

struct LiveLoans<'l> {
    program: &'l TypedProgram,
    held: HeldLoans,
    owner: &'l ChangedOwner<'l>,
}

impl LiveLoans<'_> {
    fn overlap_in(&self, expr: &TypedExpr, used_later: &Holders) -> bool {
        match &expr.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => {
                self.owner.is(*binding) && self.any_changing(used_later)
            }
            TypedExprKind::Fn(lambda) => self.overlap_in_closure(expr, lambda, used_later),
            TypedExprKind::Borrow(ReferenceKind::Mutable, place)
                if self.owner.is_changed_by(place) =>
            {
                !used_later.is_empty()
            }
            TypedExprKind::Control(control) => self.overlap_in_control(control, used_later),
            _ => self.overlap_in_operation(expr, used_later),
        }
    }

    fn overlap_in_operation(&self, expr: &TypedExpr, used_later: &Holders) -> bool {
        match PassedCall::of(expr) {
            Some(call) => self.overlap_in_call(expr, call, used_later),
            None => self.overlap_in_parts(&expr.children(), used_later),
        }
    }

    fn overlap_in_closure(
        &self,
        closure: &TypedExpr,
        lambda: &TypedLambda,
        used_later: &Holders,
    ) -> bool {
        let captures_a_change = self.owner.is_changed_in(closure);
        captures_a_change && !used_later.is_empty()
            || self.owner.is_read_in(closure) && self.any_changing(used_later)
            || self.overlap_in_block(&lambda.body, &self.held.holders_in(closure))
    }

    fn overlap_in_control(&self, control: &TypedControl, used_later: &Holders) -> bool {
        match control {
            TypedControl::Block(block) => self.overlap_in_block(block, used_later),
            TypedControl::If(condition, then, otherwise) => {
                let branches = [then, otherwise];
                let used = branches.map(|branch| self.held.holders_in(branch));
                self.overlap_in(condition, &Self::joined(used_later, used))
                    || (branches.into_iter()).any(|branch| self.overlap_in(branch, used_later))
            }
            TypedControl::Match(matched) => self.overlap_in_match(matched, used_later),
        }
    }

    fn overlap_in_match(&self, matched: &TypedMatch, used_later: &Holders) -> bool {
        let mut used = used_later.clone();
        for arm in &matched.arms {
            used.extend(self.used_in_block(&arm.body));
            for binder in arm.pattern.binders() {
                used.remove(&binder.binding);
            }
        }
        self.overlap_in(&matched.value, &used)
            || (matched.arms.iter()).any(|arm| self.overlap_in_block(&arm.body, used_later))
    }

    fn overlap_in_block(&self, block: &TypedBlock, used_later: &Holders) -> bool {
        let mut used = used_later.clone();
        block.items.iter().rev().any(|item| {
            if let TypedBodyItem::Let(binder, _) = item {
                used.remove(&binder.binding);
            }
            let overlaps = self.overlap_in(item.expr(), &used);
            used.extend(self.held.holders_in(item.expr()));
            overlaps
        })
    }

    fn overlap_in_call(&self, expr: &TypedExpr, call: PassedCall, used_later: &Holders) -> bool {
        let arguments = SplitArguments::of(call, self.owner);
        let used = Self::joined(used_later, [self.held.holders_in(call.callee)]);
        self.overlap_in_arguments(&arguments.read_first)
            || self.overlap_in_parts(&arguments.values_read_first(), &used)
            || self.overlap_in_callee(call.callee, used_later)
            || self.owner.is_changed_through(call)
                && self.change_meets_a_loan(expr, &arguments, used_later)
    }

    fn change_meets_a_loan(
        &self,
        expr: &TypedExpr,
        arguments: &SplitArguments,
        used_later: &Holders,
    ) -> bool {
        let is_one_of_several = arguments.changed.len() > 1;
        let is_beside_a_loan_used_later = !used_later.is_empty();
        let is_beside_a_lent_argument = || {
            (arguments.read_first.iter()).any(|read| self.lent().lent_by_argument(read).is_some())
        };
        let is_before_a_read =
            || (arguments.changed.iter()).any(|changed| self.reads_after_the_loan(expr, *changed));
        is_one_of_several
            || is_beside_a_loan_used_later
            || is_beside_a_lent_argument()
            || is_before_a_read()
    }

    fn overlap_in_callee(&self, callee: &TypedExpr, used_later: &Holders) -> bool {
        match &callee.kind {
            TypedExprKind::Fn(lambda) if lambda.body.repeats() => {
                let used = Self::joined(used_later, [self.held.holders_in(callee)]);
                self.overlap_in_block(&lambda.body, &used)
            }
            TypedExprKind::Fn(lambda) => self.overlap_in_block(&lambda.body, used_later),
            _ => self.overlap_in(callee, used_later),
        }
    }

    fn overlap_in_arguments(&self, arguments: &[&TypedArgument]) -> bool {
        (arguments.iter().enumerate()).any(|(position, argument)| {
            let later = &arguments[position + 1..];
            let changes = |later: &&TypedArgument| self.owner.is_changed_in(&later.value);
            let reads = |later: &&TypedArgument| self.owner.is_read_in(&later.value);
            match self.lent().lent_by_argument(argument) {
                Some(ReferenceKind::Shared) => later.iter().any(changes),
                Some(ReferenceKind::Mutable) => later.iter().any(reads),
                None => false,
            }
        })
    }

    fn overlap_in_parts(&self, parts: &[&TypedExpr], used_later: &Holders) -> bool {
        let mut used = used_later.clone();
        parts.iter().rev().any(|part| {
            let overlaps = self.overlap_in(part, &used);
            used.extend(self.held.holders_in(part));
            overlaps
        })
    }

    fn reads_after_the_loan(&self, expr: &TypedExpr, changed: usize) -> bool {
        let Some(PassedCall { callee, arguments }) = PassedCall::of(expr) else {
            return false;
        };
        let end = match &expr.kind {
            TypedExprKind::Assign(assignment) => assignment.value_position(),
            _ => arguments.len(),
        };
        let later = &arguments[changed + 1..end.max(changed + 1)];
        let reads = |argument: &TypedArgument| self.owner.is_read_in(&argument.value);
        let read_first = match later.iter().rposition(reads) {
            Some(_) if matches!(callee.kind, TypedExprKind::Fn(_)) => return true,
            Some(last) => last + 1,
            None => 0,
        };
        let holds = |argument: &TypedArgument| !self.held.holders_in(&argument.value).is_empty();
        later[read_first..].iter().any(holds)
    }

    fn lent(&self) -> LentLoans<'_> {
        LentLoans::new(&self.held, LoanTypes::new(self.program), self.owner)
    }

    fn used_in_block(&self, block: &TypedBlock) -> Holders {
        let mut used: Holders = (block.expressions())
            .flat_map(|part| self.held.holders_in(part))
            .collect();
        for item in &block.items {
            if let TypedBodyItem::Let(binder, _) = item {
                used.remove(&binder.binding);
            }
        }
        used
    }

    fn any_changing(&self, holders: &Holders) -> bool {
        (holders.iter()).any(|holder| self.held.is_changing(*holder))
    }

    fn joined(used: &Holders, others: impl IntoIterator<Item = Holders>) -> Holders {
        (used.iter().copied())
            .chain(others.into_iter().flatten())
            .collect()
    }
}
