use super::access::Move;
use super::lender::Lender;
use super::loan_place::LoanPlace;
use super::move_rules::MoveRules;
use super::moved_part::MovedPart;
use crate::ownership::matched_place::{MatchedPlace, PartReading};
use crate::types::{TypedExpr, TypedPattern, TypedPatternKind};

pub struct ArmMoves<'a> {
    pattern: &'a TypedPattern,
    scrutinee: &'a TypedExpr,
    rules: &'a MoveRules<'a>,
}

impl<'a> ArmMoves<'a> {
    pub fn new(
        pattern: &'a TypedPattern,
        scrutinee: &'a TypedExpr,
        rules: &'a MoveRules<'a>,
    ) -> Self {
        Self {
            pattern,
            scrutinee,
            rules,
        }
    }

    pub fn take_from(&self, lender: &mut Lender<'_>) {
        if let TypedPatternKind::Bind(_) = self.pattern.kind {
            (MovedPart::of(self.scrutinee, self.rules).into_iter())
                .for_each(|moved| lender.move_out(moved));
        } else {
            (self.moved_parts().into_iter()).for_each(|moved| lender.move_part_out(moved));
        }
    }

    fn moved_parts(&self) -> Vec<MovedPart> {
        let Some(matched) = LoanPlace::of(self.scrutinee).filter(|_| self.binds_a_moved_value())
        else {
            return Vec::new();
        };
        MatchedPlace::of_pattern(self.pattern, self.scrutinee, self.rules.types())
            .into_parts()
            .filter(|part| part.reading == PartReading::Bound)
            .filter_map(|part| {
                Some(MovedPart {
                    place: matched.at(matched.path().joined(&part.path)),
                    access: &Move,
                    moving: self.rules.moving(&part.part_type)?,
                    span: self.scrutinee.span,
                })
            })
            .collect()
    }

    fn binds_a_moved_value(&self) -> bool {
        (self.pattern.binders().iter()).any(|binder| self.rules.moves(&binder.ty))
    }
}
