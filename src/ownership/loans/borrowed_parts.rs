use super::declared_shape::DeclaredShape;
use super::lent_lifetimes::LentLifetimes;
use super::loan_depth::LoanDepth;
use super::loan_layer::LoanLayer;
use super::loan_rules::LoanRules;
use super::loan_shape::LoanShape;
use super::located_shapes::LocatedShapes;
use super::reference_loan::ReferenceLoan;
use crate::types::Type;

pub struct BorrowedParts<'s, 'p> {
    loans: &'s LoanRules<'p>,
}

impl<'s, 'p> BorrowedParts<'s, 'p> {
    pub fn new(loans: &'s LoanRules<'p>) -> Self {
        Self { loans }
    }

    pub fn are_moved(&self, layer: LoanLayer, holder: &Type) -> bool {
        let parts = self.behind(layer, holder);
        if parts.is_empty() {
            return self.is_moved(holder);
        }
        parts.into_iter().all(|part| self.is_moved(part))
    }

    fn is_moved(&self, part: &Type) -> bool {
        part.is_concrete() && self.loans.moves(part)
    }

    fn behind<'t>(&self, layer: LoanLayer, holder: &'t Type) -> Vec<&'t Type> {
        match LocatedShapes::new(self.loans.shapes()).of(layer, holder) {
            Some(shapes) => (shapes.iter())
                .flat_map(|shape| Self::behind_shape(shape, holder))
                .collect(),
            None => (layer.depths().depths())
                .flat_map(|depth| self.behind_depth(depth, holder))
                .collect(),
        }
    }

    fn behind_shape<'t>(shape: &LoanShape, holder: &'t Type) -> Vec<&'t Type> {
        match (shape, holder) {
            (LoanShape::Free, _) => Vec::new(),
            (
                LoanShape::Reference(ReferenceLoan::Lent, _),
                Type::Ref(_, part) | Type::Mut(_, part),
            ) => vec![part],
            (
                LoanShape::Reference(ReferenceLoan::Free, referent),
                Type::Ref(_, inner) | Type::Mut(_, inner),
            ) => Self::behind_shape(referent, inner),
            (
                LoanShape::Contained(shapes)
                | LoanShape::Declared(DeclaredShape {
                    lent: LentLifetimes::None,
                    arguments: shapes,
                    ..
                }),
                Type::Named(_, arguments),
            ) => (shapes.iter().zip(arguments))
                .flat_map(|(shape, argument)| Self::behind_shape(shape, argument))
                .collect(),
            _ => vec![holder],
        }
    }

    fn behind_depth<'t>(&self, depth: LoanDepth, holder: &'t Type) -> Vec<&'t Type> {
        match holder {
            Type::Ref(_, part) | Type::Mut(_, part) => match depth.shifted(-1) {
                Some(within) => self.behind_depth(within, part),
                None => vec![part],
            },
            Type::Named(named, _) if self.loans.shapes().parts().hides_a_lifetime(*named) => {
                vec![holder]
            }
            Type::Named(_, arguments) => (arguments.iter())
                .flat_map(|argument| self.behind_depth(depth, argument))
                .collect(),
            _ if holder.is_held_as_view() => vec![holder],
            _ => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::BorrowedParts;
    use crate::core::BindingId;
    use crate::ownership::lambda_source::LambdaSource;
    use crate::ownership::loans::declared_shape::DeclaredShape;
    use crate::ownership::loans::lent_lifetimes::LentLifetimes;
    use crate::ownership::loans::loan_depth::LoanDepth;
    use crate::ownership::loans::loan_layer::LoanLayer;
    use crate::ownership::loans::loan_rules::LoanRules;
    use crate::ownership::loans::loan_shape::LoanShape;
    use crate::ownership::loans::reference_loan::ReferenceLoan;
    use crate::types::{Type, TypeVar};

    struct PartsFixture {
        source: LambdaSource,
    }

    impl PartsFixture {
        fn new() -> Self {
            Self {
                source: LambdaSource::new(
                    r#"(defstruct (view a) :text (ref str) :in a)
                    (defn main ()
                      (local two (pair 1 2))
                      (local owned (str "a"))
                      (local viewed (->view :text "a" :in 1))
                      (println (first two) owned (:text viewed)))"#,
                ),
            }
        }

        fn open() -> Type {
            Type::Var(TypeVar::new(0))
        }

        fn owned(&self) -> Type {
            self.source.binder("owned").ty.clone()
        }

        fn lent() -> LoanShape {
            LoanShape::reference(ReferenceLoan::Lent, LoanShape::Free)
        }

        fn declared_type_of(&self, local: &str) -> BindingId {
            match self.source.binder(local).ty {
                Type::Named(named, _) => named,
                _ => panic!("`{local}` has a declared type"),
            }
        }

        fn pair_of(&self, first: Type, second: Type) -> Type {
            Type::Named(self.declared_type_of("two"), vec![first, second])
        }

        fn is_moved_at(&self, layer: LoanLayer, holder: &Type) -> bool {
            let loans = LoanRules::of(self.source.program());
            BorrowedParts::new(&loans).are_moved(layer, holder)
        }

        fn is_moved_in_the_second_part(&self, lent: LoanShape, pair: &Type) -> bool {
            let loans = LoanRules::of(self.source.program());
            let shape = LoanShape::declared(DeclaredShape {
                owner: self.declared_type_of("two"),
                lent: LentLifetimes::None,
                arguments: vec![LoanShape::Free, lent],
            });
            let layer = (loans.shapes().layer_of(shape)).expect("the second part holds a loan");
            BorrowedParts::new(&loans).are_moved(layer, pair)
        }
    }

    #[test]
    fn a_borrow_has_the_type_behind_its_reference() {
        let fixture = PartsFixture::new();
        let moved = Type::shared(fixture.owned());
        let open = Type::shared(PartsFixture::open());
        assert!(fixture.is_moved_at(LoanLayer::TOP, &moved));
        assert!(!fixture.is_moved_at(LoanLayer::TOP, &open));
        let second = LoanLayer::from(LoanDepth::at(1));
        assert!(fixture.is_moved_at(second, &Type::shared(moved)));
        assert!(!fixture.is_moved_at(second, &Type::shared(open)));
        let moved_beside_open = fixture.pair_of(
            PartsFixture::open(),
            Type::shared(Type::shared(fixture.owned())),
        );
        assert!(fixture.is_moved_at(second, &moved_beside_open));
    }

    #[test]
    fn an_open_value_beside_a_borrow_leaves_its_part_moved() {
        let fixture = PartsFixture::new();
        for moved in [
            Type::shared(fixture.owned()),
            Type::str_ref().referent().clone(),
        ] {
            let beside = fixture.pair_of(PartsFixture::open(), moved);
            assert!(fixture.is_moved_at(LoanLayer::TOP, &beside));
        }
        let open = fixture.pair_of(fixture.owned(), Type::shared(PartsFixture::open()));
        assert!(!fixture.is_moved_at(LoanLayer::TOP, &open));
        let open_beside_moved = fixture.pair_of(
            Type::shared(PartsFixture::open()),
            Type::shared(fixture.owned()),
        );
        assert!(!fixture.is_moved_at(LoanLayer::TOP, &open_beside_moved));
    }

    #[test]
    fn a_shape_tells_the_borrowed_part_from_another_borrow() {
        let fixture = PartsFixture::new();
        let open = Type::shared(PartsFixture::open());
        let moved = Type::shared(fixture.owned());
        let lent = PartsFixture::lent;
        let moved_beside_open = fixture.pair_of(open.clone(), moved.clone());
        assert!(fixture.is_moved_in_the_second_part(lent(), &moved_beside_open));
        let text = Type::str_ref().referent().clone();
        let text_beside_open = fixture.pair_of(open.clone(), text);
        assert!(fixture.is_moved_in_the_second_part(lent(), &text_beside_open));
        let open_beside_moved = fixture.pair_of(moved.clone(), open.clone());
        assert!(!fixture.is_moved_in_the_second_part(lent(), &open_beside_moved));
        let within = LoanShape::reference(ReferenceLoan::Free, lent());
        let nested = fixture.pair_of(open.clone(), Type::shared(moved));
        assert!(fixture.is_moved_in_the_second_part(within.clone(), &nested));
        let nested_open = fixture.pair_of(fixture.owned(), Type::shared(open));
        assert!(!fixture.is_moved_in_the_second_part(within, &nested_open));
    }

    #[test]
    fn a_struct_that_hides_its_borrow_is_judged_whole() {
        let fixture = PartsFixture::new();
        let view = fixture.declared_type_of("viewed");
        let of = |argument: Type| Type::Named(view, vec![argument]);
        assert!(fixture.is_moved_at(LoanLayer::TOP, &of(fixture.owned())));
        assert!(!fixture.is_moved_at(LoanLayer::TOP, &of(PartsFixture::open())));
        let moved_beside_open = fixture.pair_of(PartsFixture::open(), of(fixture.owned()));
        assert!(fixture.is_moved_at(LoanLayer::TOP, &moved_beside_open));
    }

    #[test]
    fn a_borrow_with_no_place_in_a_type_is_judged_by_the_whole_type() {
        let fixture = PartsFixture::new();
        let kept = |ty: Type| fixture.pair_of(fixture.owned(), ty);
        assert!(fixture.is_moved_at(LoanLayer::TOP, &kept(fixture.owned())));
        assert!(!fixture.is_moved_at(LoanLayer::TOP, &kept(PartsFixture::open())));
    }

    #[test]
    fn a_part_that_rust_copies_is_not_moved() {
        let fixture = PartsFixture::new();
        for copied in [Type::unit(), Type::str_ref()] {
            assert!(!fixture.is_moved_at(LoanLayer::TOP, &Type::shared(copied.clone())));
            let copied_beside_moved = fixture.pair_of(fixture.owned(), Type::shared(copied));
            assert!(!fixture.is_moved_at(LoanLayer::TOP, &copied_beside_moved));
        }
        let whole = fixture.pair_of(Type::unit(), Type::unit());
        assert!(!fixture.is_moved_at(LoanLayer::TOP, &whole));
    }

    #[test]
    fn a_part_that_rust_copies_beside_a_moved_one_is_not_moved() {
        let fixture = PartsFixture::new();
        let both = fixture.pair_of(Type::shared(Type::unit()), Type::shared(fixture.owned()));
        assert!(!fixture.is_moved_at(LoanLayer::TOP, &both));
    }
}
