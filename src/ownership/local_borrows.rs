mod local_borrow;
mod owned_fields;

pub(super) use local_borrow::{BorrowHolder, DroppedBorrow, LocalBorrow};
pub(super) use owned_fields::OwnedFields;

use super::dropped_value::DroppedValue;
use super::owned_values::OwnedValues;
use super::parameter_owner::ParameterOwner;
use super::promoted_constants::PromotedConstants;
use crate::core::{BindingId, FieldLabel};
use crate::source::Span;
use crate::types::{
    Borrow, FieldOrder, Lifetime, Type, TypedArgument, TypedBinder, TypedBlock, TypedBodyItem,
    TypedControl, TypedExpr, TypedExprKind, TypedLambda, TypedLeaf, TypedStructExpr,
};

#[derive(Clone, Copy)]
enum BorrowRoots<'e> {
    Dropped(OwnedValues<'e>, PromotedConstants<'e>),
    Lent(BindingId),
}

pub(super) struct LocalBorrows<'e> {
    lambda: &'e TypedLambda,
    roots: BorrowRoots<'e>,
    lending_fields: Option<OwnedFields<'e>>,
}

impl<'e> LocalBorrows<'e> {
    pub(super) fn dropped_in(
        lambda: &'e TypedLambda,
        owner: ParameterOwner,
        constants: PromotedConstants<'e>,
    ) -> Self {
        Self {
            lambda,
            roots: BorrowRoots::Dropped(OwnedValues::new(lambda, owner), constants),
            lending_fields: None,
        }
    }

    pub(super) fn and_through(self, fields: OwnedFields<'e>) -> Self {
        Self {
            lending_fields: Some(fields),
            ..self
        }
    }

    pub(super) fn lent_by(lambda: &'e TypedLambda, parameter: BindingId) -> Self {
        Self {
            lambda,
            roots: BorrowRoots::Lent(parameter),
            lending_fields: None,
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
            TypedExprKind::Struct(structure) => self.borrowing_struct(expr, structure),
            TypedExprKind::Variant(variant, payloads, order) => {
                self.borrowing_payload(*variant, payloads, order)
            }
            TypedExprKind::Control(control) => self.returned_from(control),
            _ => None,
        }
    }

    fn borrowing_struct(
        &self,
        expr: &'e TypedExpr,
        structure: &'e TypedStructExpr,
    ) -> Option<LocalBorrow<'e>> {
        match structure {
            TypedStructExpr::Field(..) if expr.ty.is_reference() => {
                (self.lent_by_the_owner_of(expr)).map(|lent| LocalBorrow::new(expr.span, lent))
            }
            TypedStructExpr::New(owner, fields) => self.borrowing_field(*owner, fields),
            _ => None,
        }
    }

    fn lent_by_the_owner_of(&self, field: &'e TypedExpr) -> Option<DroppedBorrow<'e>> {
        let owner = self.lending_fields?.owner_of(field)?;
        if owner.ty.is_reference() {
            self.returned(owner).map(|found| found.borrow)
        } else {
            self.dropped_root(owner)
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
        self.reached_borrow(reached)
            .map(|dropped| LocalBorrow::new(span, dropped))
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
                if self.yields_borrowed_parameter(&argument.value) {
                    return None;
                }
                self.dropped_root(&argument.value)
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
            TypedControl::Block(block) => self.returned(Self::tail_of(block)?),
            TypedControl::If(_, then, otherwise) => {
                self.returned(then).or_else(|| self.returned(otherwise))
            }
            TypedControl::Match(matched) => matched
                .arms
                .iter()
                .find_map(|arm| self.returned(Self::tail_of(&arm.body)?)),
        }
    }

    fn dropped_root(&self, borrowed: &'e TypedExpr) -> Option<DroppedBorrow<'e>> {
        let BorrowRoots::Dropped(owned, constants) = self.roots else {
            return None;
        };
        let dropped = match borrowed.place_root() {
            Some(root) => owned.of(root),
            None => (constants.dropped_temporary(borrowed))
                .or_else(|| (self.lending_fields).and_then(|_| constants.dropped_struct(borrowed))),
        }?;
        Some(DroppedBorrow { dropped, borrowed })
    }

    fn yields_borrowed_parameter(&self, value: &TypedExpr) -> bool {
        match &value.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => self
                .parameter(*binding)
                .is_some_and(|parameter| parameter.ty.is_reference()),
            TypedExprKind::Control(control) => self.branches_yield_borrowed_parameter(control),
            _ => false,
        }
    }

    fn branches_yield_borrowed_parameter(&self, control: &TypedControl) -> bool {
        match control {
            TypedControl::Block(block) => self.block_yields_borrowed_parameter(block),
            TypedControl::If(_, then, otherwise) => {
                self.yields_borrowed_parameter(then) && self.yields_borrowed_parameter(otherwise)
            }
            TypedControl::Match(matched) => matched
                .arms
                .iter()
                .all(|arm| self.block_yields_borrowed_parameter(&arm.body)),
        }
    }

    fn block_yields_borrowed_parameter(&self, block: &TypedBlock) -> bool {
        Self::tail_of(block).is_some_and(|tail| self.yields_borrowed_parameter(tail))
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

    pub(super) fn tail_of(block: &TypedBlock) -> Option<&TypedExpr> {
        match block.items.last()? {
            TypedBodyItem::Expr(expr) => Some(expr),
            TypedBodyItem::Let(..) => None,
        }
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
