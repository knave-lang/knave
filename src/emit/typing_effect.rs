use super::computed_sources::ComputedSources;
use super::fixity_judge::FixityJudge;
use super::instantiation_ledger::InstantiationLedger;
use super::need::{Need, Settling};
use crate::types::{TypedExpr, TypedExprKind, TypedLeaf};

pub(super) enum TypingEffect<'e> {
    Leaf(&'e TypedExpr, Need),
    Read(ComputedSources, Settling),
}

impl TypingEffect<'_> {
    pub(super) fn apply(self, judge: &mut FixityJudge, ledger: &mut InstantiationLedger) {
        match self {
            Self::Leaf(value, need) => {
                if let TypedExprKind::Leaf(TypedLeaf::Local(local)) = value.kind {
                    (judge.untyped_locals_mut()).receive(local, need.settling());
                }
                ledger.leaf(value, need);
            }
            Self::Read(sources, settling) => ledger.read(&sources, settling),
        }
    }
}
