use super::borrowed_value::BorrowedValue;
use super::expression_walk::ExpressionWalk;
use super::field_reads::FieldReads;
use super::holdings::ChangedHoldings;
use super::item_owner::ItemOwner;
use super::loan_place::LoanPlace;
use super::place_reading::PlaceReading;
use super::point_id::PointId;
use super::possibly_kept::PossiblyKept;
use super::walked::Walked;
use crate::types::TypedExpr;

pub struct FieldWalk<'c, 'w> {
    walk: &'c mut dyn ExpressionWalk<'w>,
}

impl<'c, 'w> FieldWalk<'c, 'w> {
    pub fn new(walk: &'c mut dyn ExpressionWalk<'w>) -> Self {
        Self { walk }
    }

    pub fn read(&mut self, field: &'w TypedExpr, at: PointId) -> Walked {
        let root = self.walk.expr(LoanPlace::owner_at_the_root(field), at);
        let mut reads = FieldReads::new(self.walk.builder().changes());
        let path = reads.path(field);
        if path.copies_its_value() {
            let held = reads.copied(field, root.held);
            return self.read_in_place(field, Walked::holding(root.end, held));
        }
        let held = reads.borrowed(field, root.held);
        let read = Walked::holding(root.end, held);
        let borrowed = if path.crosses_a_reference() {
            self.read_in_place(field, read)
        } else {
            self.lent(field, read)
        };
        if path.borrows_a_view() {
            self.possibly_coerced_away(borrowed)
        } else {
            borrowed
        }
    }

    fn possibly_coerced_away(&mut self, borrowed: Walked) -> Walked {
        let changes = self.walk.builder().changes();
        let held = ChangedHoldings::new(borrowed.held, changes).by(PossiblyKept);
        Walked::holding(borrowed.end, held)
    }

    fn read_in_place(&mut self, field: &'w TypedExpr, read: Walked) -> Walked {
        match LoanPlace::of(field).filter(|_| field.ty.is_reference()) {
            Some(place) => {
                let span = field.span;
                self.walk.read_after(read, PlaceReading { place, span })
            }
            None => read,
        }
    }

    fn lent(&mut self, field: &'w TypedExpr, read: Walked) -> Walked {
        let borrowed = BorrowedValue::shared_field(field);
        let lent = self.walk.lend_borrowed(borrowed, read);
        match LoanPlace::of(field) {
            Some(_) => lent,
            None => lent.borrowed_from(ItemOwner::of_borrowed(field)),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::ownership::loans::item_source::ItemSource;
    use crate::ownership::loans::layer_marks::LayerMarks;
    use crate::ownership::loans::temporary_source::TemporarySource;

    struct ReturnedField;

    impl ReturnedField {
        fn sources(body: &str) -> Vec<ItemSource> {
            let source = TemporarySource::new(&format!(
                "(defstruct (shelf t) :items t)\n(defn main () {body})"
            ));
            source.read_main(|facts, _| {
                (facts.origins().escapes().into_iter())
                    .map(|(layer, _)| LayerMarks::from(layer).source())
                    .collect()
            })
        }
    }

    #[test]
    fn only_the_loan_of_a_field_that_no_name_owns_records_its_owner() {
        let unnamed = ReturnedField::sources("(:items (->shelf :items (vec 1)))");
        assert_eq!(unnamed, [ItemSource::UnnamedField]);
        let named = ReturnedField::sources("(local owner (->shelf :items (vec 1))) (:items owner)");
        assert_eq!(named, [ItemSource::Unknown]);
    }
}
