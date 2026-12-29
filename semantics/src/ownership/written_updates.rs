use rustc_hash::FxHashMap;

use super::update_moves::UpdateMoves;
use super::written_update::WrittenUpdate;
use crate::source::Span;
use crate::types::{TypedExpr, TypedExprKind, TypedStructExpr};

pub struct WrittenUpdates<'r, 'p> {
    update_moves: UpdateMoves<'r, 'p>,
    updates: Vec<WrittenUpdate<'p>>,
    positions: FxHashMap<Span, usize>,
}

impl<'r, 'p> WrittenUpdates<'r, 'p> {
    pub fn new(update_moves: UpdateMoves<'r, 'p>) -> Self {
        Self {
            update_moves,
            updates: Vec::new(),
            positions: FxHashMap::default(),
        }
    }

    pub fn add(&mut self, expr: &'p TypedExpr) {
        let (TypedExprKind::Struct(TypedStructExpr::Update(_, base, _))
        | TypedExprKind::Assoc(base, ..)) = &expr.kind
        else {
            return;
        };
        let moved = self.update_moves.of(expr);
        self.update_at(expr.span).add(base, moved);
    }

    fn update_at(&mut self, span: Span) -> &mut WrittenUpdate<'p> {
        let next = self.updates.len();
        let position = *self.positions.entry(span).or_insert(next);
        if position == next {
            self.updates.push(WrittenUpdate::at(span));
        }
        &mut self.updates[position]
    }

    pub fn all(&self) -> impl Iterator<Item = &WrittenUpdate<'p>> {
        self.updates.iter()
    }
}
