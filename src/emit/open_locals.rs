use super::callee_signature::CalleeSignature;
use super::fixity::Fixity;
use super::fixity_judge::FixityJudge;
use super::generic_callees::GenericCallees;
use super::instantiation_ledger::InstantiationLedger;
use super::signature_slot::SignatureSlot;
use super::type_origins::TypeOrigins;
use crate::core::BindingId;
use crate::types::{PassedCall, TypedExpr, TypedExprKind, TypedLeaf};

pub(super) struct OpenLocals<'a> {
    callees: &'a GenericCallees<'a>,
    judge: &'a FixityJudge<'a>,
    ledger: &'a InstantiationLedger<'a>,
}

impl<'a> OpenLocals<'a> {
    pub(super) fn new(
        callees: &'a GenericCallees<'a>,
        judge: &'a FixityJudge<'a>,
        ledger: &'a InstantiationLedger<'a>,
    ) -> Self {
        Self {
            callees,
            judge,
            ledger,
        }
    }

    pub(super) fn among(&self, call: &PassedCall) -> Vec<Option<BindingId>> {
        (call.arguments.iter())
            .map(|argument| self.holding(&argument.value))
            .collect()
    }

    pub(super) fn linked_by<'e>(&self, call: &PassedCall<'e>) -> Vec<(BindingId, &'e TypedExpr)> {
        let mut links = Vec::new();
        for (position, local) in self.among(call).into_iter().enumerate() {
            for (other, argument) in call.arguments.iter().enumerate() {
                if let Some(local) = local
                    && other != position
                    && self.share_a_type(call, position, other)
                {
                    links.push((local, &argument.value));
                }
            }
        }
        links
    }

    fn share_a_type(&self, call: &PassedCall, position: usize, other: usize) -> bool {
        CalleeSignature::new(self.callees, call.callee).with_positions(|positions| {
            positions.is_some_and(|positions| {
                let generics = positions.at(SignatureSlot::Parameter(other));
                (positions.at(SignatureSlot::Parameter(position)).iter())
                    .any(|generic| generics.contains(generic))
            })
        })
    }

    fn holding(&self, value: &TypedExpr) -> Option<BindingId> {
        if let TypedExprKind::Leaf(TypedLeaf::Local(local)) = value.kind {
            let is_open = matches!(
                self.judge.judge(value, self.ledger),
                Fixity::Unfixed | Fixity::FallbackLiteral
            );
            return is_open.then_some(local);
        }
        match TypeOrigins::new(self.callees).of(value)[..] {
            [origin] => self.holding(origin),
            _ => None,
        }
    }
}
