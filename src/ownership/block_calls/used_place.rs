use crate::core::BindingId;
use crate::ownership::changed_places::ChangedPlaces;
use crate::types::{
    LentPlaces, TypedExpr, TypedExprKind, TypedLeaf, TypedStructExpr, WrittenBorrows,
};

pub(super) struct UsedPlace<'e> {
    root: BindingId,
    fields: Vec<&'e str>,
    ends_at_a_getter: bool,
}

impl<'e> UsedPlace<'e> {
    pub(super) fn of(value: &'e TypedExpr) -> Option<Self> {
        match &value.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(root)) => Some(Self::whole(*root)),
            TypedExprKind::Struct(TypedStructExpr::Field(owner, label)) => {
                let place = Self::of_owner(owner)?;
                Some(place.field(owner, &label.name))
            }
            _ => None,
        }
    }

    fn whole(root: BindingId) -> Self {
        Self {
            root,
            fields: Vec::new(),
            ends_at_a_getter: false,
        }
    }

    fn of_owner(owner: &'e TypedExpr) -> Option<Self> {
        let owner = WrittenBorrows::without_dereferenced(owner);
        match &owner.kind {
            TypedExprKind::Deref(referent) => Self::of_owner(referent),
            _ => Self::of(owner),
        }
    }

    fn field(mut self, owner: &TypedExpr, name: &'e str) -> Self {
        self.ends_at_a_getter |= LentPlaces::reads_through_getter(&owner.ty);
        if !self.ends_at_a_getter {
            self.fields.push(name);
        }
        self
    }

    pub(super) fn is_used_by(&self, value: &TypedExpr) -> bool {
        value.mentions_local(self.root) && self.overlaps_a_place_of(value)
    }

    fn overlaps_a_place_of(&self, value: &TypedExpr) -> bool {
        match UsedPlace::of(value) {
            Some(place) => self.overlaps(&place),
            None => (value.children().into_iter()).any(|child| self.overlaps_a_place_of(child)),
        }
    }

    pub(super) fn is_changed_by(&self, value: &TypedExpr) -> bool {
        self.is_among(ChangedPlaces::of(value))
            || (value.children().into_iter()).any(|child| self.is_changed_by(child))
    }

    fn is_among(&self, places: Vec<&TypedExpr>) -> bool {
        (places.into_iter())
            .filter_map(UsedPlace::of)
            .any(|place| self.overlaps(&place))
    }

    fn overlaps(&self, other: &UsedPlace) -> bool {
        self.root == other.root
            && (self.fields.iter().zip(&other.fields)).all(|(field, other)| field == other)
    }
}

#[cfg(test)]
mod tests {
    use super::UsedPlace;
    use crate::ownership::lambda_source::LambdaSource;

    struct PlacesFixture {
        source: LambdaSource,
    }

    impl PlacesFixture {
        const SOURCE: &str = "
            (defstruct point :x int :y int)
            (derive point clone copy)
            (defstruct line :start point :end point)
            (derive line clone copy)
            (defstruct size :x int :y int)
            (derive size clone copy)
            (type read-fields (fn ((ref line)) int))
            (defn read-fields (l)
              (local start (:start l))
              (local end (:end l))
              (local start-x (:x (:start l)))
              (local start-y (:y (:start l)))
              (local end-behind-a-deref (:end (deref l)))
              (local start-of-a-borrow (:start (ref l)))
              (local sum-of-start (+ (:x (:start l)) 1))
              (local whole l)
              (local other 1)
              (local sum-of-end (+ (:x (:end l)) other))
              1)
            (type read-through-bounds (where ((t (has :x int) (has :y int))) (fn ((ref t)) int)))
            (defn read-through-bounds (p)
              (local bound-x (:x p))
              (local bound-y (:y p))
              (+ bound-x bound-y))
            (defstruct shelf :left (vec int) :right (vec int))
            (type grow! (fn ((mut (vec int))) int))
            (defn grow! (xs) (push! xs 1) 1)
            (type change-fields! (fn ((mut shelf)) int))
            (defn change-fields! (s)
              (local left (:left s))
              (local grown-left (+ 1 (grow! (mut (:left s)))))
              (local grown-right (+ (len (:left s)) (grow! (mut (:right s)))))
              (+ grown-left grown-right))
            (defn main ()
              (println (read-through-bounds (ref (->point :x 1 :y 2))))
              (println (read-through-bounds (ref (->size :x 1 :y 2)))))";

        fn new() -> Self {
            Self {
                source: LambdaSource::new(Self::SOURCE),
            }
        }

        fn is_changed(&self, place: &str, value: &str) -> bool {
            UsedPlace::of(self.source.bound(place))
                .expect("the local is bound to a place")
                .is_changed_by(self.source.bound(value))
        }

        fn uses(&self, place: &str, value: &str) -> bool {
            UsedPlace::of(self.source.bound(place))
                .expect("the local is bound to a place")
                .is_used_by(self.source.bound(value))
        }
    }

    #[test]
    fn two_fields_of_one_struct_are_apart() {
        let places = PlacesFixture::new();
        assert!(!places.uses("start", "end"));
        assert!(!places.uses("start-x", "start-y"));
        assert!(!places.uses("end", "sum-of-start"));
        assert!(!places.uses("start", "sum-of-end"));
    }

    #[test]
    fn a_field_overlaps_itself_its_owner_and_its_own_fields() {
        let places = PlacesFixture::new();
        assert!(places.uses("start", "sum-of-start"));
        assert!(places.uses("start", "whole"));
        assert!(places.uses("whole", "start"));
        assert!(places.uses("start", "start-x"));
        assert!(places.uses("start-x", "start"));
    }

    #[test]
    fn a_field_behind_a_deref_is_a_field_of_the_local() {
        let places = PlacesFixture::new();
        assert!(!places.uses("start", "end-behind-a-deref"));
        assert!(places.uses("end", "end-behind-a-deref"));
    }

    #[test]
    fn a_field_of_a_borrowed_local_uses_the_whole_local() {
        assert!(PlacesFixture::new().uses("end", "start-of-a-borrow"));
    }

    #[test]
    fn two_fields_read_through_a_bound_use_the_whole_value() {
        assert!(PlacesFixture::new().uses("bound-x", "bound-y"));
    }

    #[test]
    fn a_change_of_one_field_leaves_the_other_unchanged() {
        let places = PlacesFixture::new();
        assert!(places.is_changed("left", "grown-left"));
        assert!(!places.is_changed("left", "grown-right"));
    }
}
