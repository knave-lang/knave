use super::item_source::ItemSource;
use super::layer_change::LayerChange;
use super::layer_marks::LayerMarks;
use super::loan_layer::LoanLayer;
use super::loan_place::LoanPlace;
use super::loan_shapes::LoanShapes;
use super::stored_parts::StoredParts;
use crate::types::{Type, TypedExpr, TypedProgram};

#[derive(Debug, PartialEq, Eq)]
pub enum StoredItems {
    BehindAFieldRead,
    BehindAReference,
}

impl StoredItems {
    pub fn of(value: &TypedExpr, program: &TypedProgram) -> Option<Self> {
        let Type::Ref(_, referent) = &value.ty else {
            return None;
        };
        if !program.type_holds_borrow(referent) {
            return None;
        }
        let stored = StoredParts::new(program.declarations.types());
        if LoanPlace::is_a_field_read(value) && !stored.give_a_shared_reference_to(value) {
            Some(Self::BehindAFieldRead)
        } else {
            Some(Self::BehindAReference)
        }
    }
}

impl LayerChange for StoredItems {
    fn change(&self, layer: LoanLayer, _shapes: &LoanShapes<'_>) -> Vec<LoanLayer> {
        let source = match (self, LayerMarks::from(layer).source()) {
            (_, ItemSource::UnnamedField | ItemSource::BorrowedTemporary)
            | (Self::BehindAFieldRead, _) => ItemSource::StoredReference,
            (Self::BehindAReference, _) => ItemSource::Unknown,
        };
        vec![layer & source]
    }
}

#[cfg(test)]
mod tests {
    use super::{ItemSource, LayerChange, LayerMarks, LoanLayer, LoanShapes, StoredItems};
    use crate::ownership::lambda_source::LambdaSource;

    #[test]
    fn only_a_stored_reference_to_a_value_with_a_borrow_marks_its_items() {
        let source = LambdaSource::new(
            "(defstruct (shelf t) :items t)
            (defn main ()
              (local texts (vec \"a\"))
              (local numbers (ref (vec 1)))
              (local lent (ref texts))
              (local field (:items (->shelf :items (vec \"a\"))))
              (local copied (:items (->shelf :items (ref texts))))
              (println 1))",
        );
        let items = |name| StoredItems::of(source.bound(name), source.program());
        assert_eq!(items("texts"), None);
        assert_eq!(items("numbers"), None);
        assert_eq!(items("lent"), Some(StoredItems::BehindAReference));
        assert_eq!(items("field"), Some(StoredItems::BehindAFieldRead));
        assert_eq!(items("copied"), Some(StoredItems::BehindAReference));
    }

    #[test]
    fn a_reference_to_an_unnamed_value_marks_each_item_as_stored() {
        let source = LambdaSource::new("(defn main () (println 1))");
        let shapes = LoanShapes::new(source.program());
        for unnamed in [ItemSource::UnnamedField, ItemSource::BorrowedTemporary] {
            let stored = StoredItems::BehindAReference.change(LoanLayer::TOP & unnamed, &shapes);
            let sources: Vec<ItemSource> = (stored.into_iter())
                .map(|layer| LayerMarks::from(layer).source())
                .collect();
            assert_eq!(sources, [ItemSource::StoredReference]);
        }
    }
}
