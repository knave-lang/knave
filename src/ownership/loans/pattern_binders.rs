use super::changed_holdings::ChangedHoldings;
use super::declared_parts::DeclaredPart;
use super::holdings::Holdings;
use super::layer_changes::LayerChanges;
use super::read_from::ReadFrom;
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
        matched: &Holdings,
    ) -> Vec<(&'w TypedBinder, Holdings)> {
        self.bind(pattern, matched);
        self.bound
    }

    fn bind(&mut self, pattern: &'w TypedPattern, held: &Holdings) {
        let parts = self.changes.shapes().parts();
        match &pattern.kind {
            TypedPatternKind::Wildcard | TypedPatternKind::Literal(..) => {}
            TypedPatternKind::Bind(binder) => self.bound.push((binder, held.clone())),
            TypedPatternKind::Variant(variant, patterns) => {
                self.bind_parts(patterns, &parts.of_variant(*variant), held);
            }
            TypedPatternKind::Struct(owner, patterns) => {
                self.bind_parts(patterns, &parts.of_owner(*owner), held);
            }
        }
    }

    fn bind_parts(
        &mut self,
        patterns: &'w [TypedPattern],
        parts: &[DeclaredPart<'w>],
        held: &Holdings,
    ) {
        for (position, pattern) in patterns.iter().enumerate() {
            let read = match parts.get(position) {
                Some(part) => ChangedHoldings::new(held.clone(), self.changes).by(ReadFrom {
                    part: *part,
                    absent_references: 0,
                }),
                None => held.clone(),
            };
            self.bind(pattern, &read);
        }
    }
}
