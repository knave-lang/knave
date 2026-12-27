use std::rc::Rc;

use super::call_site::CallSite;
use super::callback_items::CallbackItems;
use super::expression_walk::ExpressionWalk;
use super::holdings::Holdings;
use super::item_reads::ItemReads;
use super::layer_changes::LayerChanges;
use super::loan_rules::LoanRules;
use super::passed_holdings::PassedHoldings;
use super::result_holder::ResultHolder;
use super::returned::Returned;
use super::returned_from::{PassedPart, ReturnedFrom, UnnamedLoans};
use super::returned_holdings::ReturnedHoldings;
use crate::types::{PositionTie, TemplateTies, Type, TypedExpr};

pub struct CallResult<'c, 'w> {
    site: &'c CallSite<'w>,
    rules: &'w LoanRules<'w>,
    ties: Option<TemplateTies>,
    kept_arguments: Vec<usize>,
}

impl<'c, 'w> CallResult<'c, 'w> {
    pub fn new(site: &'c CallSite<'w>, rules: &'w LoanRules<'w>) -> Self {
        Self {
            site,
            rules,
            ties: rules.ties().of(site.callee()),
            kept_arguments: rules
                .ties()
                .of_results()
                .opaque_result_captures(site.callee()),
        }
    }

    pub fn item_reads(&self, walk: &dyn ExpressionWalk<'w>) -> ItemReads {
        self.item_callbacks()
            .map(|callback| walk.item_reads(callback))
            .fold(ItemReads::default(), ItemReads::merged)
    }

    fn item_callbacks(&self) -> impl Iterator<Item = &'w TypedExpr> + '_ {
        let arguments = self.site.arguments();
        let reads_items = (0..arguments.len())
            .any(|position| self.tie_at(position) == Some(PositionTie::HeldThroughCallbacks));
        arguments
            .iter()
            .map(|argument| &argument.value)
            .filter(move |value| reads_items && matches!(value.ty, Type::Function(..)))
    }

    pub fn holdings(
        &self,
        passed: Vec<PassedHoldings>,
        items: &CallbackItems,
        changes: &mut LayerChanges<'w>,
    ) -> Holdings {
        let mut returned = ReturnedHoldings::new(items, changes);
        passed
            .into_iter()
            .enumerate()
            .filter_map(|(position, passed)| {
                let tie = self.tie_at(position)?;
                let part = if passed.is_empty() {
                    Returned::Whole
                } else {
                    self.returned_part(position)
                };
                Some(returned.through(tie, passed, part))
            })
            .fold(Holdings::default(), Holdings::merged)
    }

    fn returned_part(&self, position: usize) -> Returned<'w> {
        let holder = self.result_holder();
        if holder != ResultHolder::Iterator && self.kept_arguments.contains(&position) {
            return Returned::Whole;
        }
        if self
            .rules
            .ties()
            .of_results()
            .only_guesses_the_ties_of(self.site.callee())
        {
            return Returned::Possible;
        }
        self.returned_from(position, holder)
            .map_or(Returned::Possible, Returned::Declared)
    }

    fn returned_from(&self, position: usize, holder: ResultHolder) -> Option<ReturnedFrom<'w>> {
        let function = self
            .rules
            .ties()
            .of_results()
            .declared_type(self.site.callee())?;
        function.parameters()?.get(position)?;
        Some(ReturnedFrom {
            function: Rc::new(function),
            position,
            argument: self.site.parameter(position)?,
            result: self.site.result()?,
            passed: PassedPart::Held,
            unnamed: UnnamedLoans::Kept,
            holder,
        })
    }

    fn result_holder(&self) -> ResultHolder {
        let pipelines = self.rules.borrow_holding_types().pipelines();
        let returns_an_iterator = self
            .site
            .result()
            .is_some_and(|result| pipelines.holds_an_iterator(result));
        if returns_an_iterator {
            ResultHolder::Iterator
        } else {
            ResultHolder::Value
        }
    }

    fn tie_at(&self, position: usize) -> Option<PositionTie> {
        let tie = self.ties.as_ref().and_then(|ties| ties.tie_at(position));
        if self.kept_arguments.contains(&position) && tie != Some(PositionTie::HeldThroughCallbacks)
        {
            return Some(PositionTie::Held);
        }
        tie
    }
}
