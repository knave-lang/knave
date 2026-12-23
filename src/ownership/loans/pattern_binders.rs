use super::changed_holdings::ChangedHoldings;
use super::declared_parts::DeclaredPart;
use super::holdings::Holdings;
use super::layer_changes::LayerChanges;
use super::matched_value::MatchedValue;
use super::read_from::ReadFrom;
use super::unplaced_loans::UnplacedLoans;
use crate::types::{TypedBinder, TypedPattern, TypedPatternKind};

pub struct PatternBinders<'c, 'w> {
    changes: &'c mut LayerChanges<'w>,
    bound: Vec<(&'w TypedBinder, Holdings)>,
}

impl<'c, 'w> PatternBinders<'c, 'w> {
    pub fn new(changes: &'c mut LayerChanges<'w>) -> Self {
        Self {
            changes,
            bound: Vec::new(),
        }
    }

    pub fn holding(
        mut self,
        pattern: &'w TypedPattern,
        matched: MatchedValue<'_>,
    ) -> Vec<(&'w TypedBinder, Holdings)> {
        self.bind(pattern, matched);
        self.bound
    }

    fn bind(&mut self, pattern: &'w TypedPattern, matched: MatchedValue<'_>) {
        if matched.holds_nothing() {
            let binders = pattern.binders().into_iter();
            self.bound
                .extend(binders.map(|binder| (binder, Holdings::default())));
            return;
        }
        let parts = self.changes.shapes().parts();
        match &pattern.kind {
            TypedPatternKind::Wildcard | TypedPatternKind::Literal(..) => {}
            TypedPatternKind::Bind(binder) => self.bound.push((binder, matched.held.clone())),
            TypedPatternKind::Variant(variant, patterns) => {
                self.bind_parts(patterns, &parts.of_variant(*variant), matched);
            }
            TypedPatternKind::Struct(owner, patterns) => {
                self.bind_parts(patterns, &parts.of_owner(*owner), matched);
            }
        }
    }

    fn bind_parts(
        &mut self,
        patterns: &'w [TypedPattern],
        parts: &[DeclaredPart<'w>],
        matched: MatchedValue<'_>,
    ) {
        let shapes = self.changes.shapes();
        let unplaced = UnplacedLoans::new(shapes.program()).reach_a_part_of(matched.ty);
        for (pattern, part) in patterns.iter().zip(parts) {
            let change = ReadFrom {
                part: *part,
                absent_references: 0,
                unplaced,
            };
            let read = ChangedHoldings::new(matched.held.clone(), self.changes).by(change);
            let parameters = shapes.parts().type_parameters(part.owner);
            let parameters = parameters.unwrap_or_default();
            let read = MatchedValue {
                ty: &part.type_within(matched.ty, parameters),
                held: &read,
            };
            self.bind(pattern, read);
        }
    }
}
