use super::outlived_borrow_problems::OutlivedBorrow;
use crate::ownership::loans::body_facts::BodyFacts;
use crate::ownership::loans::labeled_spans::LabeledSpans;
use crate::ownership::loans::scopes::value_results::ValueResults;
use crate::source::Span;
use crate::types::TypedDefinition;

pub struct ReportedResult {
    borrowed: Vec<Span>,
}

impl ReportedResult {
    pub fn of(definition: &TypedDefinition, facts: &BodyFacts<'_>, labeled: &LabeledSpans) -> Self {
        let borrowed = if Self::is_labeled(definition, labeled) {
            let returned = facts.origins().returned_places();
            returned.iter().map(|lent| lent.span()).collect()
        } else {
            Vec::new()
        };
        Self { borrowed }
    }

    fn is_labeled(definition: &TypedDefinition, labeled: &LabeledSpans) -> bool {
        (definition.with_lambda())
            .and_then(|(_, lambda)| lambda.body.tail())
            .is_some_and(|result| {
                (ValueResults::innermost(result).iter()).any(|given| labeled.labels(given.span))
            })
    }

    pub fn holds(&self, borrow: &OutlivedBorrow) -> bool {
        self.borrowed.contains(&borrow.borrowed)
    }
}
