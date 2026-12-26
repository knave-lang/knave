use super::called_templates::CalledTemplates;
use super::callee_signature::CalleeSignature;
use super::declared_payloads::DeclaredPayloads;
use super::generic_callees::GenericCallees;
use super::generic_positions::GenericPositions;
use super::signature_slot::SignatureSlot;
use super::template_reading::TemplateReading;
use super::type_origins::TypeOrigins;
use crate::core::FieldLabel;
use crate::types::{PassedCall, TypedExpr, TypedExprKind, TypedLeaf, TypedStructExpr};

pub(super) struct SettledLocals<'a> {
    callees: &'a GenericCallees<'a>,
}

impl<'a> SettledLocals<'a> {
    pub(super) fn new(callees: &'a GenericCallees<'a>) -> Self {
        Self { callees }
    }

    pub(super) fn of<'e>(&self, value: &'e TypedExpr) -> Vec<&'e TypedExpr> {
        if matches!(value.kind, TypedExprKind::Leaf(TypedLeaf::Local(_))) {
            return vec![value];
        }
        (self.settled_parts(value).into_iter())
            .flat_map(|part| self.of(part))
            .collect()
    }

    fn settled_parts<'e>(&self, value: &'e TypedExpr) -> Vec<&'e TypedExpr> {
        match &value.kind {
            TypedExprKind::Struct(TypedStructExpr::Field(owner, label)) => (self
                .settles_the_owner(owner, label)
                .then_some(&**owner)
                .into_iter())
            .collect(),
            _ => PassedCall::of(value).map_or_else(
                || TypeOrigins::new(self.callees).of(value),
                |call| self.settled_arguments(&call),
            ),
        }
    }

    fn settles_the_owner(&self, owner: &TypedExpr, label: &FieldLabel) -> bool {
        DeclaredPayloads::of_field(self.callees.program(), &owner.ty, label).is_some_and(|field| {
            let positions = field.positions();
            positions.at(SignatureSlot::Parameter(0)) == positions.at(SignatureSlot::Result)
        })
    }

    fn settled_arguments<'e>(&self, call: &PassedCall<'e>) -> Vec<&'e TypedExpr> {
        if !self.shares_its_types(call.callee) {
            return Vec::new();
        }
        CalleeSignature::new(self.callees, call.callee).with_positions(|positions| {
            (call.arguments.iter().enumerate())
                .filter(|(position, _)| {
                    positions.is_some_and(|each| Self::is_fixed_by_the_result(each, *position))
                })
                .map(|(_, argument)| &argument.value)
                .collect()
        })
    }

    fn shares_its_types(&self, callee: &TypedExpr) -> bool {
        (CalledTemplates::new(self.callees.program(), self.callees.plan()))
            .of(callee)
            .is_none_or(|template| {
                matches!(
                    TemplateReading::of(&template.template),
                    TemplateReading::Components
                        | TemplateReading::ReceiverAndComponents
                        | TemplateReading::IndexedComponents
                )
            })
    }

    fn is_fixed_by_the_result(positions: &GenericPositions, position: usize) -> bool {
        let result = positions.at(SignatureSlot::Result);
        (positions.at(SignatureSlot::Parameter(position)).iter())
            .all(|generic| result.contains(generic))
    }
}
