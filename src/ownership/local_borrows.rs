mod local_borrow;

pub(super) use local_borrow::{BorrowHolder, DroppedBorrow, LocalBorrow};

use super::dropped_temporaries::DroppedTemporaries;
use super::dropped_value::DroppedValue;
use super::owned_values::OwnedValues;
use super::parameter_owner::ParameterOwner;
use super::promoted_constants::PromotedConstants;
use crate::core::{BindingId, FieldLabel};
use crate::source::Span;
use crate::types::{
    Borrow, FieldOrder, Lifetime, Type, TypedArgument, TypedBinder, TypedControl, TypedExpr,
    TypedExprKind, TypedLambda, TypedLeaf, TypedStructExpr,
};

enum BorrowRoots<'e> {
    Dropped(OwnedValues<'e>, DroppedTemporaries<'e>),
    Lent(BindingId),
}

pub(super) struct LocalBorrows<'e> {
    lambda: &'e TypedLambda,
    roots: BorrowRoots<'e>,
}

impl<'e> LocalBorrows<'e> {
    pub(super) fn dropped_in(
        lambda: &'e TypedLambda,
        owner: ParameterOwner,
        constants: PromotedConstants<'e>,
    ) -> Self {
        Self {
            lambda,
            roots: BorrowRoots::Dropped(
                OwnedValues::new(lambda, owner),
                DroppedTemporaries::new(vec![lambda], constants),
            ),
        }
    }

    pub(super) fn lent_by(lambda: &'e TypedLambda, parameter: BindingId) -> Self {
        Self {
            lambda,
            roots: BorrowRoots::Lent(parameter),
        }
    }

    pub(super) fn closures_in(value: &TypedExpr) -> Vec<&TypedLambda> {
        value
            .children()
            .into_iter()
            .flat_map(Self::lambdas_in)
            .collect()
    }

    fn lambdas_in(value: &TypedExpr) -> Vec<&TypedLambda> {
        let nested = value.children().into_iter().flat_map(Self::lambdas_in);
        match &value.kind {
            TypedExprKind::Fn(lambda) => std::iter::once(lambda.as_ref()).chain(nested).collect(),
            _ => nested.collect(),
        }
    }

    pub(super) fn returned(&self, expr: &'e TypedExpr) -> Option<LocalBorrow<'e>> {
        match &expr.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => self
                .lent_reference(*binding)
                .map(|dropped| DroppedBorrow {
                    dropped,
                    borrowed: expr,
                })
                .map(|lent| LocalBorrow::new(expr.span, lent)),
            TypedExprKind::Borrow(_, inner) => self
                .dropped_root(inner)
                .map(|dropped| LocalBorrow::new(expr.span, dropped)),
            TypedExprKind::Call(callee, arguments) if expr.ty.holds_reference() => {
                self.borrowing_call(expr.span, callee, arguments)
            }
            TypedExprKind::Struct(TypedStructExpr::New(owner, fields)) => {
                self.borrowing_field(*owner, fields)
            }
            TypedExprKind::Variant(variant, payloads, order) => {
                self.borrowing_payload(*variant, payloads, order)
            }
            TypedExprKind::Control(control) => self.returned_from(control),
            _ => None,
        }
    }

    fn borrowing_call(
        &self,
        span: Span,
        callee: &'e TypedExpr,
        arguments: &'e [TypedArgument],
    ) -> Option<LocalBorrow<'e>> {
        let Type::Function(_, parameters, result) = &callee.ty else {
            return None;
        };
        let result_lifetimes = WrittenLifetimes::of(result);
        let reached = arguments
            .iter()
            .zip(parameters)
            .filter(|(_, parameter)| result_lifetimes.reached_by(parameter))
            .map(|(argument, _)| argument);
        let dropped = if Self::is_a_closure(callee) {
            self.lent_to_a_closure().reached_borrow(reached)
        } else {
            self.reached_borrow(reached)
        };
        dropped.map(|dropped| LocalBorrow::new(span, dropped))
    }

    fn is_a_closure(callee: &TypedExpr) -> bool {
        !matches!(
            callee.kind,
            TypedExprKind::Leaf(TypedLeaf::Global(..) | TypedLeaf::Rust(_))
        )
    }

    pub(super) fn lent_to_a_closure(&self) -> Self {
        let roots = match &self.roots {
            BorrowRoots::Dropped(owned, temporaries) => {
                BorrowRoots::Dropped(*owned, temporaries.taken_by_a_closure())
            }
            BorrowRoots::Lent(parameter) => BorrowRoots::Lent(*parameter),
        };
        Self {
            lambda: self.lambda,
            roots,
        }
    }

    fn reached_borrow(
        &self,
        mut reached: impl Iterator<Item = &'e TypedArgument>,
    ) -> Option<DroppedBorrow<'e>> {
        match self.roots {
            BorrowRoots::Dropped(..) => self.borrow_of_every(reached),
            BorrowRoots::Lent(_) => reached.find_map(|argument| self.borrowed_by(argument)),
        }
    }

    fn borrow_of_every(
        &self,
        reached: impl Iterator<Item = &'e TypedArgument>,
    ) -> Option<DroppedBorrow<'e>> {
        let dropped: Vec<DroppedBorrow> = reached
            .map(|argument| self.borrowed_by(argument))
            .collect::<Option<_>>()?;
        dropped.into_iter().next()
    }

    pub(super) fn borrowed_by(&self, argument: &'e TypedArgument) -> Option<DroppedBorrow<'e>> {
        match argument.borrow {
            Borrow::Shared | Borrow::Mutable if !argument.value.ty.holds_reference() => {
                self.dropped_when_lent(&argument.value)
            }
            _ => self.returned(&argument.value).map(|found| found.borrow),
        }
    }

    fn borrowing_field(
        &self,
        owner: BindingId,
        fields: &'e [(FieldLabel, TypedExpr)],
    ) -> Option<LocalBorrow<'e>> {
        fields.iter().find_map(|(label, value)| {
            self.returned(value)
                .map(|found| found.held_by(BorrowHolder::Field(owner, label)))
        })
    }

    fn borrowing_payload(
        &self,
        variant: BindingId,
        payloads: &'e [TypedExpr],
        order: &FieldOrder,
    ) -> Option<LocalBorrow<'e>> {
        payloads.iter().enumerate().find_map(|(written, value)| {
            let holder = BorrowHolder::Payload(variant, order.field_of(written));
            self.returned(value).map(|found| found.held_by(holder))
        })
    }

    fn returned_from(&self, control: &'e TypedControl) -> Option<LocalBorrow<'e>> {
        match control {
            TypedControl::Block(block) => self.returned(block.tail()?),
            TypedControl::If(_, then, otherwise) => {
                self.returned(then).or_else(|| self.returned(otherwise))
            }
            TypedControl::Match(matched) => matched
                .arms
                .iter()
                .find_map(|arm| self.returned(arm.body.tail()?)),
        }
    }

    fn dropped_when_lent(&self, lent: &'e TypedExpr) -> Option<DroppedBorrow<'e>> {
        let dropped = match (&self.roots, lent.place_root()) {
            (BorrowRoots::Dropped(owned, _), Some(root)) => owned.of(root),
            (BorrowRoots::Dropped(_, temporaries), None) => temporaries.lent_to_a_call(lent),
            (BorrowRoots::Lent(_), _) => None,
        }?;
        Some(DroppedBorrow {
            dropped,
            borrowed: lent,
        })
    }

    fn dropped_root(&self, borrowed: &'e TypedExpr) -> Option<DroppedBorrow<'e>> {
        let dropped = match (&self.roots, borrowed.place_root()) {
            (BorrowRoots::Dropped(owned, _), Some(root)) => owned.of(root),
            (BorrowRoots::Dropped(_, temporaries), None) => temporaries.borrowed(borrowed),
            (BorrowRoots::Lent(_), _) => None,
        }?;
        Some(DroppedBorrow { dropped, borrowed })
    }

    fn lent_reference(&self, binding: BindingId) -> Option<DroppedValue> {
        match self.roots {
            BorrowRoots::Lent(parameter) if parameter == binding => self
                .parameter(binding)
                .map(|lent| DroppedValue::ClosureParameter(lent.span)),
            _ => None,
        }
    }

    fn parameter(&self, binding: BindingId) -> Option<&'e TypedBinder> {
        self.lambda
            .params
            .iter()
            .find(|parameter| parameter.binding == binding)
    }
}

struct WrittenLifetimes(Vec<BindingId>);

impl WrittenLifetimes {
    fn of(ty: &Type) -> Self {
        let mut lifetimes = Vec::new();
        Self::collect(ty, &mut lifetimes);
        Self(lifetimes)
    }

    fn collect(ty: &Type, lifetimes: &mut Vec<BindingId>) {
        if let Some(Lifetime::Written(lifetime)) = ty.reference_lifetime() {
            lifetimes.push(lifetime);
        }
        ty.parts()
            .into_iter()
            .for_each(|part| Self::collect(part, lifetimes));
    }

    fn reached_by(&self, parameter: &Type) -> bool {
        if self.0.is_empty() {
            return parameter.holds_reference();
        }
        WrittenLifetimes::of(parameter)
            .0
            .iter()
            .any(|lifetime| self.0.contains(lifetime))
    }
}
