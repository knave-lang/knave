use super::dropped_value::DroppedValue;
use super::owned_values::OwnedValues;
use super::parameter_owner::ParameterOwner;
use super::promoted_constants::PromotedConstants;
use super::yielded_parameters::YieldedParameters;
use crate::core::{BindingId, FieldLabel};
use crate::source::Span;
use crate::types::{
    Borrow, DefinitionTable, FieldOrder, Lifetime, StoredLenders, Type, TypedArgument, TypedBlock,
    TypedBodyItem, TypedControl, TypedExpr, TypedExprKind, TypedLambda, TypedLeaf, TypedStructExpr,
};

pub(super) struct LocalBorrow<'e> {
    pub span: Span,
    pub dropped: DroppedValue,
    pub holders: Vec<BorrowHolder<'e>>,
}

impl<'e> LocalBorrow<'e> {
    fn new(span: Span, dropped: DroppedValue) -> Self {
        Self {
            span,
            dropped,
            holders: Vec::new(),
        }
    }

    fn held_by(mut self, holder: BorrowHolder<'e>) -> Self {
        self.holders.push(holder);
        self
    }
}

pub(super) enum BorrowHolder<'e> {
    Field(BindingId, &'e FieldLabel),
    Payload(BindingId, usize),
}

#[derive(Clone, Copy)]
enum BorrowRoots<'e> {
    Dropped(OwnedValues<'e>, PromotedConstants<'e>, &'e StoredLenders),
    Lent(BindingId),
}

pub(super) struct LocalBorrows<'e> {
    parameters: YieldedParameters<'e>,
    roots: BorrowRoots<'e>,
}

impl<'e> LocalBorrows<'e> {
    pub(super) fn dropped_in(
        lambda: &'e TypedLambda,
        owner: ParameterOwner,
        constants: PromotedConstants<'e>,
    ) -> Self {
        let owned = OwnedValues::new(lambda, owner);
        Self {
            parameters: YieldedParameters::new(lambda),
            roots: BorrowRoots::Dropped(owned, constants, constants.stored_lenders()),
        }
    }

    pub(super) fn lent_by(lambda: &'e TypedLambda, parameter: BindingId) -> Self {
        Self {
            parameters: YieldedParameters::new(lambda),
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
        let (stored, lent): (Vec<_>, Vec<_>) = (arguments.iter().zip(parameters).enumerate())
            .filter(|(_, (_, parameter))| result_lifetimes.reached_by(parameter))
            .partition(|(position, _)| self.lends_what_it_stores(callee, *position));
        let mut stored = stored.into_iter().map(|(_, (argument, _))| argument);
        stored
            .find_map(|argument| self.dropped_by(&argument.value))
            .or_else(|| self.reached_borrow(lent.into_iter().map(|(_, (argument, _))| argument)))
            .map(|dropped| LocalBorrow::new(span, dropped))
    }

    fn lends_what_it_stores(&self, callee: &TypedExpr, position: usize) -> bool {
        match self.roots {
            BorrowRoots::Dropped(_, _, lenders) => (DefinitionTable::called_global(callee))
                .is_some_and(|function| lenders.include(function, position)),
            BorrowRoots::Lent(_) => false,
        }
    }

    fn dropped_by(&self, value: &'e TypedExpr) -> Option<DroppedValue> {
        self.returned(value).map(|found| found.dropped)
    }

    fn reached_borrow(
        &self,
        mut reached: impl Iterator<Item = &'e TypedArgument>,
    ) -> Option<DroppedValue> {
        match self.roots {
            BorrowRoots::Dropped(..) => self.borrow_of_every(reached),
            BorrowRoots::Lent(_) => reached.find_map(|argument| self.borrowed_by(argument)),
        }
    }

    fn borrow_of_every(
        &self,
        reached: impl Iterator<Item = &'e TypedArgument>,
    ) -> Option<DroppedValue> {
        let dropped: Vec<DroppedValue> = reached
            .map(|argument| self.borrowed_by(argument))
            .collect::<Option<_>>()?;
        dropped.into_iter().next()
    }

    pub(super) fn borrowed_by(&self, argument: &'e TypedArgument) -> Option<DroppedValue> {
        match argument.borrow {
            Borrow::Shared | Borrow::Mutable if !argument.value.ty.holds_reference() => {
                if self.parameters.are_borrowed_in(&argument.value) {
                    return None;
                }
                self.dropped_root(&argument.value)
            }
            _ => self.dropped_by(&argument.value),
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

    fn dropped_root(&self, borrowed: &TypedExpr) -> Option<DroppedValue> {
        let BorrowRoots::Dropped(owned, constants, _) = self.roots else {
            return None;
        };
        match borrowed.place_root() {
            Some(root) => owned.of(root),
            None => Self::temporary(borrowed, constants),
        }
    }

    fn temporary(borrowed: &TypedExpr, constants: PromotedConstants) -> Option<DroppedValue> {
        constants.dropped_temporary(borrowed)
    }

    fn lent_reference(&self, binding: BindingId) -> Option<DroppedValue> {
        match self.roots {
            BorrowRoots::Lent(parameter) if parameter == binding => self
                .parameters
                .parameter(binding)
                .map(|lent| DroppedValue::ClosureParameter(lent.span)),
            _ => None,
        }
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
