use super::callee_signature::CalleeSignature;
use super::declared_payloads::DeclaredPayloads;
use super::generic_callees::GenericCallees;
use super::generic_positions::GenericPositions;
use super::signature_slot::SignatureSlot;
use crate::core::FieldLabel;
use crate::types::{
    PassedCall, TypedBlock, TypedBodyItem, TypedControl, TypedExpr, TypedExprKind, TypedLeaf,
    TypedStructExpr,
};

pub(super) struct TypeOrigins<'a> {
    callees: &'a GenericCallees<'a>,
}

impl<'a> TypeOrigins<'a> {
    pub(super) fn new(callees: &'a GenericCallees<'a>) -> Self {
        Self { callees }
    }

    pub(super) fn of<'e>(&self, value: &'e TypedExpr) -> Vec<&'e TypedExpr> {
        match &value.kind {
            TypedExprKind::Fn(lambda) => Self::tail(&lambda.body).into_iter().collect(),
            TypedExprKind::Control(control) => Self::branches(control),
            TypedExprKind::Struct(TypedStructExpr::Field(owner, label)) => {
                self.owner(owner, label).into_iter().collect()
            }
            TypedExprKind::Struct(TypedStructExpr::New(binding, fields)) => {
                let declared =
                    DeclaredPayloads::of_struct(self.callees.program(), *binding, fields);
                Self::generic_payloads(&declared, fields.iter().map(|(_, value)| value))
            }
            _ => match PassedCall::of(value) {
                Some(call) => self.call(&call),
                None => value.children(),
            },
        }
    }

    fn generic_payloads<'e>(
        declared: &DeclaredPayloads,
        values: impl Iterator<Item = &'e TypedExpr>,
    ) -> Vec<&'e TypedExpr> {
        let positions = declared.positions();
        (values.enumerate())
            .filter(|(position, _)| Self::reaches_the_result(&positions, *position))
            .map(|(_, value)| value)
            .collect()
    }

    fn tail(block: &TypedBlock) -> Option<&TypedExpr> {
        match block.items.last() {
            Some(TypedBodyItem::Expr(tail)) => Some(tail),
            _ => None,
        }
    }

    fn branches(control: &TypedControl) -> Vec<&TypedExpr> {
        match control {
            TypedControl::Block(block) => Self::tail(block).into_iter().collect(),
            TypedControl::If(_, then, otherwise) => vec![then, otherwise],
            TypedControl::Match(matched) => (matched.arms.iter())
                .filter_map(|arm| Self::tail(&arm.body))
                .collect(),
        }
    }

    fn owner<'e>(&self, owner: &'e TypedExpr, label: &FieldLabel) -> Option<&'e TypedExpr> {
        DeclaredPayloads::of_field(self.callees.program(), &owner.ty, label)
            .is_none_or(|field| field.mention_a_generic())
            .then_some(owner)
    }

    fn call<'e>(&self, call: &PassedCall<'e>) -> Vec<&'e TypedExpr> {
        let arguments = call.arguments.iter().map(|argument| &argument.value);
        if !Self::declares_its_type(call.callee) {
            return std::iter::once(call.callee).chain(arguments).collect();
        }
        CalleeSignature::new(self.callees, call.callee).with_positions(|positions| {
            (arguments.enumerate())
                .filter(|(position, _)| {
                    positions.is_some_and(|each| Self::reaches_the_result(each, *position))
                })
                .map(|(_, argument)| argument)
                .collect()
        })
    }

    fn declares_its_type(callee: &TypedExpr) -> bool {
        match &callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(_, _)) => true,
            TypedExprKind::Leaf(TypedLeaf::Rust(template)) => template.has_written_type(),
            _ => false,
        }
    }

    fn reaches_the_result(positions: &GenericPositions, position: usize) -> bool {
        let result = positions.at(SignatureSlot::Result);
        (positions.at(SignatureSlot::Parameter(position)).iter())
            .any(|generic| result.contains(generic))
    }
}
