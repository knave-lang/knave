use rustc_hash::FxHashMap;

use super::destructor_move_problems::{MapField, TakenFields, UpdateFix};
use super::update_moves::{UpdateMove, UpdateMoves};
use crate::core::BindingArena;
use crate::source::Span;
use crate::types::{TypedExpr, TypedExprKind, TypedStructExpr};

pub struct WrittenUpdates<'r, 'p> {
    update_moves: UpdateMoves<'r, 'p>,
    updates: Vec<WrittenUpdate<'p>>,
    positions: FxHashMap<Span, usize>,
}

pub struct WrittenUpdate<'p> {
    span: Span,
    updated_places: usize,
    moves: Vec<UpdateMove<'p>>,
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
        let update = self.update_at(expr.span);
        update.updated_places += usize::from(base.is_place());
        update.moves.extend(moved);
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

impl<'p> WrittenUpdate<'p> {
    fn at(span: Span) -> Self {
        Self {
            span,
            updated_places: 0,
            moves: Vec::new(),
        }
    }

    pub fn moves(&self) -> &[UpdateMove<'p>] {
        &self.moves
    }

    pub fn taken<'n>(&self, bindings: &'n BindingArena) -> Vec<TakenFields<'n>> {
        let mut taken: Vec<TakenFields<'n>> = Vec::new();
        for moved in &self.moves {
            let owner = bindings.get(moved.owner).name();
            match taken.iter_mut().find(|fields| fields.owner == owner) {
                Some(fields) => fields.add(&moved.names),
                None => taken.push(TakenFields {
                    names: moved.names.clone(),
                    owner,
                }),
            }
        }
        taken
    }

    pub fn map(&self) -> Option<&MapField> {
        self.moves.iter().find_map(|moved| moved.map.as_ref())
    }

    pub fn reported_span(&self) -> Span {
        match self.moves.as_slice() {
            [only] => only.span,
            _ => self.span,
        }
    }

    pub fn fix(&self) -> &UpdateFix {
        match self.moves.as_slice() {
            [only] if self.updated_places <= 1 => &only.fix,
            _ => &UpdateFix::ChangeValueInPlace,
        }
    }
}
