use super::body_builder::BodyBuilder;
use super::loan_place::LoanPlace;
use super::loan_rules::LoanRules;
use super::walked::Walked;
use crate::ownership::unproven_flows::UnprovenFlows;
use crate::types::{Type, TypedBinder, TypedBlock, TypedBodyItem};

pub struct BlockEnd<'w> {
    rules: &'w LoanRules<'w>,
    block: &'w TypedBlock,
}

impl<'w> BlockEnd<'w> {
    pub fn new(rules: &'w LoanRules<'w>, block: &'w TypedBlock) -> Self {
        Self { rules, block }
    }

    pub fn close(&self, builder: &mut BodyBuilder<'_>, walked: Walked) -> Walked {
        let Some(flows) = self.rules.ties().unproven_flows() else {
            return walked;
        };
        let end = builder.join(&[walked.end]);
        for binder in self.locals() {
            if self.may_lend_to_the_value(flows, &binder.ty) {
                let place = LoanPlace::of_binding(binder.binding);
                builder.lender(end).end_scope_of(place, binder.span);
                builder.lender(end).receive(&walked.held, binder.span);
            }
        }
        Walked::holding(end, walked.held)
    }

    fn locals(&self) -> impl Iterator<Item = &'w TypedBinder> {
        (self.block.items.iter()).filter_map(|item| match item {
            TypedBodyItem::Let(binder, _) => Some(binder),
            _ => None,
        })
    }

    fn may_lend_to_the_value(&self, flows: &UnprovenFlows<'_>, owner: &Type) -> bool {
        self.block
            .tail()
            .filter(|tail| self.rules.borrow_holding_types().include(&tail.ty))
            .is_none_or(|tail| flows.referents().may_borrow_from(&tail.ty, owner))
    }
}
