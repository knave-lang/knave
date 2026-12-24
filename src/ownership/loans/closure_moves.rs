use std::cell::OnceCell;
use std::collections::BTreeSet;

use super::expression_walk::ExpressionWalk;
use super::item_sources::ItemSources;
use super::part_moves::PartMoves;
use super::part_placement::PartPlacement;
use super::type_moves::TypeMoves;
use crate::types::{Type, TypedArgument, TypedExpr};

pub struct ClosureMoves<'c, 'w> {
    walk: &'c dyn ExpressionWalk<'w>,
    closures: Vec<CalledClosure<'c, 'w>>,
}

struct CalledClosure<'c, 'w> {
    closure: &'w TypedExpr,
    taken: &'c [Type],
    made: &'c Type,
    kept_from_parameters: OnceCell<Vec<PartMoves>>,
}

struct ReachedValue<'c> {
    ty: &'c Type,
    moves: PartMoves,
}

impl<'c, 'w> ClosureMoves<'c, 'w> {
    pub fn new(
        walk: &'c dyn ExpressionWalk<'w>,
        parameters: &'c [Type],
        arguments: &'w [TypedArgument],
    ) -> Self {
        let closures = (parameters.iter().zip(arguments))
            .filter_map(|(parameter, argument)| CalledClosure::of(parameter, &argument.value))
            .collect();
        Self { walk, closures }
    }

    pub fn between(&self, from: &'c Type, to: &Type) -> PartMoves {
        (self.closures.iter().zip(self.made_from(from, to)))
            .map(|(called, made)| called.placed_in(to).after(&Vec::from_iter(made).into()))
            .collect()
    }

    fn made_from(&self, from: &'c Type, to: &Type) -> Vec<BTreeSet<PartPlacement>> {
        let mut made = vec![BTreeSet::new(); self.closures.len()];
        let mut pending = vec![ReachedValue {
            ty: from,
            moves: PartMoves::unchanged(),
        }];
        while let Some(value) = pending.pop() {
            let used = (self.closures.iter().zip(&mut made))
                .filter(|(called, _)| self.is_used(called, to));
            for (called, made) in used {
                let added: Vec<PartPlacement> = (called.made_from(&value, self.walk).placements())
                    .filter(|placement| made.insert(*placement))
                    .collect();
                if !added.is_empty() {
                    pending.push(ReachedValue {
                        ty: called.made,
                        moves: added.into(),
                    });
                }
            }
        }
        made
    }

    fn is_used(&self, called: &CalledClosure<'c, 'w>, to: &Type) -> bool {
        !called.placed_in(to).lose_everything()
            || self.closures.iter().any(|next| next.takes(called.made))
    }
}

impl<'c, 'w> CalledClosure<'c, 'w> {
    fn of(parameter: &'c Type, closure: &'w TypedExpr) -> Option<Self> {
        let Type::Function(_, taken, made) = parameter else {
            return None;
        };
        Some(Self {
            closure,
            taken,
            made,
            kept_from_parameters: OnceCell::new(),
        })
    }

    fn placed_in(&self, to: &Type) -> PartMoves {
        TypeMoves::new(self.made, to).to_a_possible_part()
    }

    fn takes(&self, value: &Type) -> bool {
        (self.taken.iter())
            .any(|taken| !(TypeMoves::new(value, taken).to_a_shared_part()).lose_everything())
    }

    fn made_from(&self, value: &ReachedValue<'_>, walk: &dyn ExpressionWalk<'w>) -> PartMoves {
        if !self.takes(value.ty) {
            return PartMoves::default();
        }
        let kept = (self.kept_from_parameters).get_or_init(|| self.walked_parameters(walk));
        (self.taken.iter().zip(kept))
            .map(|(taken, kept)| {
                let given = TypeMoves::new(value.ty, taken).to_a_shared_part();
                kept.after(&given.after(&value.moves))
            })
            .collect()
    }

    fn walked_parameters(&self, walk: &dyn ExpressionWalk<'w>) -> Vec<PartMoves> {
        let Some(lambda) = ItemSources::lambda_of(self.closure, walk) else {
            return vec![PartMoves::spread(); self.taken.len()];
        };
        let facts = walk.facts_apart(lambda);
        let roots = facts.origins().item_roots();
        (lambda.params.iter())
            .map(|parameter| roots.parts_held_from(parameter.binding))
            .collect()
    }
}
