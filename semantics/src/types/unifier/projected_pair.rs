use super::substitution::Substitution;
use crate::types::projection::ProjectionTable;
use crate::types::ty::Type;

pub(super) struct ProjectedPair<'p, 's> {
    substitution: Substitution<'p>,
    projections: &'p ProjectionTable,
    sides: [&'s Type; 2],
}

impl<'p, 's> ProjectedPair<'p, 's> {
    pub(super) fn new(
        substitution: Substitution<'p>,
        projections: &'p ProjectionTable,
        sides: [&'s Type; 2],
    ) -> Self {
        Self {
            substitution,
            projections,
            sides,
        }
    }

    pub(super) fn normalized(&self) -> Option<[Type; 2]> {
        if self.is_open() && self.shares_rigid_head() {
            return None;
        }
        match self.sides.map(|side| self.normalized_side(side)) {
            [None, None] => None,
            [left, right] => Some([
                left.unwrap_or_else(|| self.sides[0].clone()),
                right.unwrap_or_else(|| self.sides[1].clone()),
            ]),
        }
    }

    pub(super) fn awaits_shared_owner(&self) -> bool {
        self.names_one_type() && self.projects() && self.is_open()
    }

    pub(super) fn projected_first(&self) -> Option<[&'s Type; 2]> {
        let [left, right] = self.sides;
        [[left, right], [right, left]]
            .into_iter()
            .find(|[projected, other]| self.awaits_owner(projected, other))
    }

    fn names_one_type(&self) -> bool {
        matches!(self.sides, [Type::Named(left, _), Type::Named(right, _)] if left == right)
    }

    fn is_open(&self) -> bool {
        (self.sides.iter()).any(|side| self.substitution.resolve(side).has_vars())
    }

    fn shares_rigid_head(&self) -> bool {
        self.sides[0].shares_head_with(self.sides[1]) && !self.projects()
    }

    fn projects(&self) -> bool {
        matches!(self.sides[0], Type::Named(binding, _) if self.projections.is_projection(*binding))
    }

    fn normalized_side(&self, side: &Type) -> Option<Type> {
        self.projections.normalize(&self.substitution.resolve(side))
    }

    fn awaits_owner(&self, projected: &Type, other: &Type) -> bool {
        self.projections.awaits_owner(
            &self.substitution.resolve(projected),
            &self.substitution.resolve(other),
        )
    }
}
