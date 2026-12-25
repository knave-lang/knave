use super::body_builder::BodyBuilder;
use super::call_result::CallResult;
use super::call_site::CallSite;
use super::callback_items::CallbackItems;
use super::followed_calls::FollowedCalls;
use super::holdings::Holdings;
use super::item_reads::ItemReads;
use super::layer_probes::LayerProbes;
use super::loan_rules::LoanRules;
use super::passed_holdings::PassedHoldings;
use super::point_id::PointId;
use super::probed_value::ProbedValue;
use super::seen_functions::SeenFunctions;
use crate::types::{Type, TypedExpr};

pub struct FunctionReads<'w> {
    rules: &'w LoanRules<'w>,
}

impl<'w> FunctionReads<'w> {
    pub fn new(rules: &'w LoanRules<'w>) -> Self {
        Self { rules }
    }

    pub fn of(&self, callback: &'w TypedExpr) -> ItemReads {
        match &callback.ty {
            Type::Function(_, _, result) if !self.rules.borrow_holding_types().include(result) => {
                ItemReads::default()
            }
            Type::Function(_, parameters, _) if self.has_known_ties(callback) => {
                self.returned_by(callback, parameters.len())
            }
            _ => ItemReads::whole(),
        }
    }

    fn has_known_ties(&self, callback: &TypedExpr) -> bool {
        self.rules.ties().of_results().of(callback).is_some()
    }

    fn returned_by(&self, callback: &'w TypedExpr, parameters: usize) -> ItemReads {
        let site = CallSite::new(callback, &[], self.rules);
        let mut builder = BodyBuilder::from(self.rules.shapes());
        let probes = LayerProbes {
            value: ProbedValue::Item,
        }
        .held(&mut builder.lender(PointId::ENTRY));
        let passed = (0..parameters)
            .map(|_| PassedHoldings::from(probes.clone()))
            .collect();
        let items = CallbackItems::from(ItemReads::whole());
        let held = CallResult::new(&site, self.rules).holdings(passed, &items, builder.changes());
        let held = site.kept_by_the_result(held, Holdings::default());
        let facts = builder.into_facts(held, SeenFunctions::default());
        ItemReads::of_probes(&facts.origins(), &FollowedCalls::default())
    }
}
