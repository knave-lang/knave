use super::arrival::Arrival;
use crate::core::{ParsedTemplate, TemplateExpression};

pub(super) struct IndexedPlace {
    indexes: Vec<Option<usize>>,
}

impl IndexedPlace {
    const COLLECTION: usize = 0;

    pub(super) fn of_template(template: &str) -> Option<Self> {
        let parsed = ParsedTemplate::parse(template).ok()?;
        let operation = parsed.operation();
        Self::of(operation.expression().ok()?)
    }

    pub(super) fn of(expression: &TemplateExpression) -> Option<Self> {
        let mut place = match expression.unwrapped() {
            TemplateExpression::Reference { value, .. } => value.unwrapped(),
            TemplateExpression::Assignment(None, place, value) => {
                value.placeholder()?;
                place.unwrapped()
            }
            _ => return None,
        };
        let mut indexes = Vec::new();
        while let TemplateExpression::Index(collection, index) = place {
            indexes.insert(0, index.placeholder());
            place = collection.unwrapped();
        }
        let is_indexed = place.placeholder() == Some(Self::COLLECTION) && !indexes.is_empty();
        is_indexed.then_some(Self { indexes })
    }

    pub(super) fn collection_read(&self) -> Arrival {
        Self::arrival(self.indexes[0])
    }

    pub(super) fn element_read(&self) -> Option<Arrival> {
        self.indexes.get(1).copied().map(Self::arrival)
    }

    fn arrival(index: Option<usize>) -> Arrival {
        index.map_or(Arrival::Completed, Arrival::Beside)
    }
}
