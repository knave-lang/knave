use std::rc::Rc;

use super::expression_walk::ExpressionWalk;
use super::point_id::PointId;
use super::struct_update::StructUpdate;
use super::walked::Walked;
use crate::core::{BindingId, FieldLabel};
use crate::ownership::loan_slots::{
    PartLinks, PartMoves, Slot, SlotLinks, SlotMove, SlotPath, SlotStep,
};
use crate::types::{Type, TypedExpr, TypedExprKind, TypedStructExpr};

pub struct BuiltValueWalk<'c, 'w> {
    walk: &'c mut dyn ExpressionWalk<'w>,
}

impl<'c, 'w> BuiltValueWalk<'c, 'w> {
    pub fn new(walk: &'c mut dyn ExpressionWalk<'w>) -> Self {
        Self { walk }
    }

    pub fn walk(&mut self, built: &'w TypedExpr, at: PointId) -> Walked {
        let start = Walked::at(at);
        if let Some(update) = StructUpdate::of(built) {
            return self.struct_updated(&update, at);
        }
        match &built.kind {
            TypedExprKind::Struct(TypedStructExpr::New(structure, fields)) => {
                self.fields(*structure, fields, start)
            }
            TypedExprKind::Variant(variant, payloads, order) => {
                payloads
                    .iter()
                    .enumerate()
                    .fold(start, |walked, (written, payload)| {
                        self.part(walked, payload, |parts| {
                            parts.variant_moves(*variant, order.field_of(written))
                        })
                    })
            }
            TypedExprKind::Assoc(collection, keys, item) => {
                self.updated(collection, (keys, item), at)
            }
            TypedExprKind::Try { value, .. } => self.part(start, value, |_| {
                Rc::new(PartMoves::out_of_the_first_argument())
            }),
            _ => built
                .children()
                .into_iter()
                .fold(start, |walked, child| self.scattered(walked, child)),
        }
    }

    fn struct_updated(&mut self, update: &StructUpdate<'w>, at: PointId) -> Walked {
        let read = self.walk.expr(update.base(), at);
        let rules = self.walk.rules();
        let base = if update.keeps_borrows_of_its_base(rules) {
            let kept = update.links_of_the_kept_fields(rules);
            Walked::holding(read.end, read.held.moved(&kept))
        } else {
            Walked::at(read.end)
        };
        self.fields(update.structure(), update.fields(), base)
    }

    fn fields(
        &mut self,
        structure: BindingId,
        fields: &'w [(FieldLabel, TypedExpr)],
        start: Walked,
    ) -> Walked {
        fields.iter().fold(start, |walked, (label, value)| {
            self.part(walked, value, |parts| {
                parts.field_moves(structure, &label.name)
            })
        })
    }

    fn updated(
        &mut self,
        collection: &'w TypedExpr,
        (keys, item): (&'w [TypedExpr], &'w TypedExpr),
        at: PointId,
    ) -> Walked {
        let read = self.walk.expr(collection, at);
        let moved = self.walk.moved_after(read, collection);
        let keyed = keys
            .iter()
            .fold(moved, |walked, key| self.scattered(walked, key));
        self.part(keyed, item, |_| {
            Rc::new(Self::into_item(&collection.ty, keys.len()).into())
        })
    }

    fn into_item(collection: &Type, keys: usize) -> SlotLinks {
        let mut item = Slot::TOP;
        let mut held = collection;
        for _ in 0..keys {
            let Type::Named(_, arguments) = held else {
                return SlotLinks::everywhere();
            };
            let Some((last, others)) = arguments.split_last() else {
                return SlotLinks::everywhere();
            };
            item = item.step(SlotStep::Argument(others.len()));
            held = last;
        }
        if item.is_exact() {
            SlotMove::subtree(SlotPath::TOP, item.path()).into()
        } else {
            SlotLinks::everywhere()
        }
    }

    fn scattered(&mut self, walked: Walked, value: &'w TypedExpr) -> Walked {
        self.part(walked, value, |_| Rc::new(PartMoves::everywhere()))
    }

    fn part(
        &mut self,
        walked: Walked,
        value: &'w TypedExpr,
        moves: impl FnOnce(&PartLinks) -> Rc<PartMoves>,
    ) -> Walked {
        let next = self.walk.expr(value, walked.end);
        if next.held.is_empty() {
            return Walked::holding(next.end, walked.held);
        }
        let parts = self.walk.rules().fields().parts();
        let moves = if parts.slots().detail().tells_parts_apart() {
            moves(parts)
        } else {
            Rc::new(PartMoves::in_place())
        };
        let built = walked.held.merged(next.held.moved(moves.built()));
        Walked::holding(next.end, built)
    }
}
