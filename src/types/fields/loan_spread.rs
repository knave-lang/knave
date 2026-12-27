use super::changed_owner::ChangedOwner;
use super::held_loans::HeldLoans;
use super::lent_loans::LentLoans;
use super::loan_types::LoanTypes;
use crate::core::{BindingId, ReferenceKind};
use crate::types::argument_order::ChangedArguments;
use crate::types::passing::PassedCall;
use crate::types::typed::{
    TypedArgument, TypedBinder, TypedBlock, TypedBodyItem, TypedControl, TypedExpr, TypedExprKind,
    TypedLambda, TypedMatch,
};

pub(super) struct LoanSpread<'p> {
    types: LoanTypes<'p>,
    owner: &'p ChangedOwner<'p>,
    changed: ChangedArguments<'p>,
    held: HeldLoans,
    has_grown: bool,
}

impl<'p> LoanSpread<'p> {
    pub(super) fn new(
        types: LoanTypes<'p>,
        owner: &'p ChangedOwner<'p>,
        changed: ChangedArguments<'p>,
    ) -> Self {
        Self {
            types,
            owner,
            changed,
            held: HeldLoans::default(),
            has_grown: false,
        }
    }

    pub(super) fn through(mut self, value: &TypedExpr) -> HeldLoans {
        loop {
            self.has_grown = false;
            self.spread(value, &[]);
            if !self.has_grown {
                return self.held;
            }
        }
    }

    fn spread(&mut self, expr: &TypedExpr, repeated: &[TypedBinder]) {
        match &expr.kind {
            TypedExprKind::Control(TypedControl::Block(block)) => self.spread_lets(block),
            TypedExprKind::Fn(lambda) => return self.spread_in_body(lambda),
            TypedExprKind::Control(TypedControl::Match(matched)) => self.spread_match(matched),
            TypedExprKind::Recur(arguments) => self.spread_arguments(arguments, repeated),
            _ => {
                if let Some(call) = PassedCall::of(expr) {
                    self.spread_call(call);
                }
            }
        }
        for child in expr.children() {
            self.spread(child, repeated);
        }
    }

    fn spread_in_body(&mut self, lambda: &TypedLambda) {
        self.spread_lets(&lambda.body);
        for part in lambda.body.expressions() {
            self.spread(part, &lambda.params);
        }
    }

    fn spread_lets(&mut self, block: &TypedBlock) {
        for item in &block.items {
            if let TypedBodyItem::Let(binder, value) = item {
                let lent = self.lent().lent_by(value);
                self.hold(binder.binding, lent);
            }
        }
    }

    fn spread_match(&mut self, matched: &TypedMatch) {
        let lent = self.lent().lent_by_place(&matched.value);
        for arm in &matched.arms {
            for binder in arm.pattern.binders() {
                self.hold_if_able(binder, lent);
            }
            self.spread_lets(&arm.body);
        }
    }

    fn spread_call(&mut self, call: PassedCall) {
        if let TypedExprKind::Fn(lambda) = &call.callee.kind {
            self.spread_arguments(call.arguments, &lambda.params);
        }
        let lent = self.lent().lent_by_arguments(call.arguments);
        for (_, place) in self.changed.of(call) {
            if self.types.may_hold(&place.ty)
                && let Some(root) = place.place_root()
            {
                self.hold(root, lent);
            }
        }
        self.spread_to_closures(call.arguments);
    }

    fn spread_to_closures(&mut self, arguments: &[TypedArgument]) {
        for (position, argument) in arguments.iter().enumerate() {
            if let TypedExprKind::Fn(lambda) = &argument.value.kind {
                let others = [&arguments[..position], &arguments[position + 1..]];
                let lent = others.map(|others| self.lent().lent_by_arguments(others));
                self.hold_each(&lambda.params, HeldLoans::strongest(lent));
            }
        }
    }

    fn hold_each(&mut self, binders: &[TypedBinder], lent: Option<ReferenceKind>) {
        for binder in binders {
            self.hold_if_able(binder, lent);
        }
    }

    fn spread_arguments(&mut self, arguments: &[TypedArgument], parameters: &[TypedBinder]) {
        for (argument, parameter) in arguments.iter().zip(parameters) {
            let lent = self.lent().lent_by_argument(argument);
            self.hold_if_able(parameter, lent);
        }
    }

    fn hold_if_able(&mut self, binder: &TypedBinder, lent: Option<ReferenceKind>) {
        if self.types.may_hold(&binder.ty) {
            self.hold(binder.binding, lent);
        }
    }

    fn hold(&mut self, holder: BindingId, lent: Option<ReferenceKind>) {
        let known = self.held.kind(holder);
        if let Some(lent) = lent
            && !self.owner.is(holder)
            && known != Some(lent)
            && known != Some(ReferenceKind::Mutable)
        {
            self.held.add(holder, lent);
            self.has_grown = true;
        }
    }

    fn lent(&self) -> LentLoans<'_> {
        LentLoans::new(&self.held, self.types, self.owner)
    }
}
