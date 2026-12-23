use super::map_field::MapField;
use super::taken_fields::TakenFields;
use super::update_fix::UpdateFix;
use super::update_move::UpdateMove;
use crate::core::BindingArena;
use crate::source::Span;
use crate::types::TypedExpr;

pub struct WrittenUpdate<'p> {
    span: Span,
    updated_places: usize,
    moves: Vec<UpdateMove<'p>>,
}

impl<'p> WrittenUpdate<'p> {
    pub fn at(span: Span) -> Self {
        Self {
            span,
            updated_places: 0,
            moves: Vec::new(),
        }
    }

    pub fn add(&mut self, base: &TypedExpr, moved: Option<UpdateMove<'p>>) {
        self.updated_places += usize::from(base.is_place());
        self.moves.extend(moved);
    }

    pub fn moves(&self) -> &[UpdateMove<'p>] {
        &self.moves
    }

    pub fn taken<'n>(&self, bindings: &'n BindingArena) -> Vec<TakenFields<'n>> {
        let mut taken: Vec<TakenFields<'n>> = Vec::new();
        for moved in &self.moves {
            let owner = bindings.get(moved.owner).name();
            match taken.iter_mut().find(|fields| fields.owner() == owner) {
                Some(fields) => fields.add(&moved.names),
                None => taken.push(TakenFields::new(&moved.names, owner)),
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
