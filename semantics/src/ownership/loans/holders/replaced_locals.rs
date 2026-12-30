use crate::ownership::loans::point_id::PointId;
use crate::ownership::loans::point_index::PointIndex;
use crate::ownership::loans::value_use::ValueUse;
use crate::types::{TypedExpr, TypedExprKind, WholeWrite};

#[derive(Default)]
pub struct ReplacedLocals {
    places: Vec<(PointId, ValueUse)>,
}

impl ReplacedLocals {
    pub fn record(&mut self, expr: &TypedExpr, point: PointId) {
        let place = Self::replaced_by(expr).map(|place| (point, place));
        self.places.extend(place);
    }

    fn replaced_by(expr: &TypedExpr) -> Option<ValueUse> {
        let TypedExprKind::Assign(assignment) = &expr.kind else {
            return None;
        };
        let place = WholeWrite::of(assignment)?.replaced_place()?;
        place.path.is_empty().then(|| ValueUse {
            binding: place.root,
            span: assignment.place().value.span,
        })
    }

    pub fn include(&self, used: &ValueUse) -> bool {
        (self.places.iter())
            .any(|(_, place)| place.binding == used.binding && place.span.contains(used.span))
    }

    pub fn indexed(self, points: usize) -> PointIndex<ValueUse> {
        PointIndex::of(self.places, points)
    }
}
