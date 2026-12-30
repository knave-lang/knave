use super::expression_walk::ExpressionWalk;
use super::pending::PendingPoints;
use super::point_id::PointId;
use super::struct_update::StructUpdate;
use super::walked::Walked;
use crate::core::{BindingId, FieldLabel};
use crate::ownership::loan_slots::{Slot, SlotLinks, SlotMove, SlotStep, TracedPart};
use crate::types::{AccessPath, AccessStep, Type, TypedExpr, TypedExprKind, TypedStructExpr};

pub struct BuiltValueWalk<'c, 'w> {
    walk: &'c mut dyn ExpressionWalk<'w>,
    drops_plainly: bool,
}

impl<'c, 'w> BuiltValueWalk<'c, 'w> {
    pub fn new(walk: &'c mut dyn ExpressionWalk<'w>) -> Self {
        Self {
            walk,
            drops_plainly: true,
        }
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
                        let field = order.field_of(written);
                        self.part(walked, payload, TracedPart::Payload(*variant, field))
                    })
            }
            TypedExprKind::Assoc(collection, path, item) => {
                self.updated(collection, (path, item), at)
            }
            TypedExprKind::Try { value, .. } => {
                let item = SlotMove::OUT_OF_THE_FIRST_ARGUMENT.into();
                self.part(start, value, TracedPart::BuiltAlong(item))
            }
            _ => built
                .children()
                .into_iter()
                .fold(start, |walked, child| self.scattered(walked, child)),
        }
    }

    fn struct_updated(&mut self, update: &StructUpdate<'w>, at: PointId) -> Walked {
        let read = self.walk.expr(update.base(), at);
        self.keep(update.base());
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
            self.part(
                walked,
                value,
                TracedPart::NamedField(structure, &label.name),
            )
        })
    }

    fn updated(
        &mut self,
        collection: &'w TypedExpr,
        (path, item): (&'w AccessPath<TypedExpr>, &'w TypedExpr),
        at: PointId,
    ) -> Walked {
        let read = self.walk.expr(collection, at);
        self.keep(collection);
        let moved = self.walk.moved_after(read, collection);
        let keyed = path
            .keys()
            .fold(moved, |walked, key| self.scattered(walked, key));
        let into_item = Self::into_item(&collection.ty, path);
        self.part(keyed, item, TracedPart::BuiltAlong(into_item))
    }

    pub fn into_item<K>(collection: &Type, path: &AccessPath<K>) -> SlotLinks {
        let mut item = Slot::TOP;
        let mut held = collection;
        for step in path.steps() {
            let (AccessStep::Index(_) | AccessStep::MapKey(_), Type::Named(_, arguments)) =
                (step, held)
            else {
                return SlotLinks::everywhere();
            };
            let Some((last, others)) = arguments.split_last() else {
                return SlotLinks::everywhere();
            };
            item = item.step(SlotStep::Argument(others.len()));
            held = last;
        }
        SlotMove::subtree(Slot::TOP, item).into()
    }

    fn scattered(&mut self, walked: Walked, value: &'w TypedExpr) -> Walked {
        self.part(
            walked,
            value,
            TracedPart::BuiltAlong(SlotLinks::everywhere()),
        )
    }

    fn part(&mut self, walked: Walked, value: &'w TypedExpr, part: TracedPart<'_>) -> Walked {
        let next = self.walk.taken(value, walked.end);
        self.hold(&walked, next.end);
        self.keep(value);
        if next.held.is_empty() {
            return Walked::holding(next.end, walked.held);
        }
        let moves = self.walk.rules().values().moves_of(part);
        let built = walked.held.merged(next.held.moved(moves.built()));
        Walked::holding(next.end, built)
    }

    fn hold(&mut self, built: &Walked, part_end: PointId) {
        let through = PendingPoints::through_a_later_part(built.end, part_end);
        let pending = if self.drops_plainly {
            through
        } else {
            through.on_every_path()
        };
        (self.walk.builder().locals().pending()).hold(&built.held, pending);
    }

    fn keep(&mut self, part: &TypedExpr) {
        let owned = self.walk.rules().owned_types();
        self.drops_plainly &= owned.drop_plainly_beneath_borrows(&part.ty);
    }
}
