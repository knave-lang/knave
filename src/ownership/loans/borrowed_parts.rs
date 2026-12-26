use super::lent_lifetimes::LentLifetimes;
use super::loan_depth::LoanDepth;
use super::loan_layer::LoanLayer;
use super::loan_shape::{DeclaredShape, LoanShape, ReferenceLoan};
use super::loan_shapes::LoanShapes;
use super::located_shapes::LocatedShapes;
use crate::types::Type;

pub struct BorrowedParts<'s, 'p> {
    shapes: &'s LoanShapes<'p>,
}

impl<'s, 'p> BorrowedParts<'s, 'p> {
    pub fn new(shapes: &'s LoanShapes<'p>) -> Self {
        Self { shapes }
    }

    pub fn have_known_types(&self, layer: LoanLayer, holder: &Type) -> bool {
        let parts = self.behind(layer, holder);
        if parts.is_empty() {
            return holder.is_concrete();
        }
        parts.into_iter().all(Type::is_concrete)
    }

    fn behind<'t>(&self, layer: LoanLayer, holder: &'t Type) -> Vec<&'t Type> {
        match LocatedShapes::new(self.shapes).of(layer, holder) {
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
            Type::Named(named, _) if self.shapes.parts().hides_a_lifetime(*named) => vec![holder],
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
    use crate::ownership::loans::lent_lifetimes::LentLifetimes;
    use crate::ownership::loans::loan_depth::LoanDepth;
    use crate::ownership::loans::loan_layer::LoanLayer;
    use crate::ownership::loans::loan_shape::{DeclaredShape, LoanShape, ReferenceLoan};
    use crate::ownership::loans::loan_shapes::LoanShapes;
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
                      (local viewed (->view :text "a" :in 1))
                      (println (first two) (:text viewed)))"#,
                ),
            }
        }

        fn open() -> Type {
            Type::Var(TypeVar::new(0))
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

        fn is_known_at(&self, layer: LoanLayer, holder: &Type) -> bool {
            let shapes = LoanShapes::new(self.source.program());
            BorrowedParts::new(&shapes).have_known_types(layer, holder)
        }

        fn is_known_in_the_second_part(&self, lent: LoanShape, pair: &Type) -> bool {
            let shapes = LoanShapes::new(self.source.program());
            let shape = LoanShape::declared(DeclaredShape {
                owner: self.declared_type_of("two"),
                lent: LentLifetimes::None,
                arguments: vec![LoanShape::Free, lent],
            });
            let layer = (shapes.layer_of(shape)).expect("the second part holds a loan");
            BorrowedParts::new(&shapes).have_known_types(layer, pair)
        }
    }

    #[test]
    fn a_borrow_has_the_type_behind_its_reference() {
        let fixture = PartsFixture::new();
        let known = Type::shared(Type::unit());
        let open = Type::shared(PartsFixture::open());
        assert!(fixture.is_known_at(LoanLayer::TOP, &known));
        assert!(!fixture.is_known_at(LoanLayer::TOP, &open));
        let second = LoanLayer::from(LoanDepth::at(1));
        assert!(fixture.is_known_at(second, &Type::shared(known)));
        assert!(!fixture.is_known_at(second, &Type::shared(open)));
        let known_beside_open = fixture.pair_of(
            PartsFixture::open(),
            Type::shared(Type::shared(Type::unit())),
        );
        assert!(fixture.is_known_at(second, &known_beside_open));
    }

    #[test]
    fn an_open_value_beside_a_borrow_leaves_its_type_known() {
        let fixture = PartsFixture::new();
        for known in [
            Type::shared(Type::unit()),
            Type::str_ref().referent().clone(),
        ] {
            let beside = fixture.pair_of(PartsFixture::open(), known);
            assert!(fixture.is_known_at(LoanLayer::TOP, &beside));
        }
        let open = fixture.pair_of(Type::unit(), Type::shared(PartsFixture::open()));
        assert!(!fixture.is_known_at(LoanLayer::TOP, &open));
        let open_beside_known = fixture.pair_of(
            Type::shared(PartsFixture::open()),
            Type::shared(Type::unit()),
        );
        assert!(!fixture.is_known_at(LoanLayer::TOP, &open_beside_known));
    }

    #[test]
    fn a_shape_tells_the_borrowed_part_from_another_borrow() {
        let fixture = PartsFixture::new();
        let open = Type::shared(PartsFixture::open());
        let known = Type::shared(Type::unit());
        let lent = PartsFixture::lent;
        let known_beside_open = fixture.pair_of(open.clone(), known.clone());
        assert!(fixture.is_known_in_the_second_part(lent(), &known_beside_open));
        let text = Type::str_ref().referent().clone();
        let text_beside_open = fixture.pair_of(open.clone(), text);
        assert!(fixture.is_known_in_the_second_part(lent(), &text_beside_open));
        let open_beside_known = fixture.pair_of(known.clone(), open.clone());
        assert!(!fixture.is_known_in_the_second_part(lent(), &open_beside_known));
        let within = LoanShape::reference(ReferenceLoan::Free, lent());
        let nested = fixture.pair_of(open.clone(), Type::shared(known));
        assert!(fixture.is_known_in_the_second_part(within.clone(), &nested));
        let nested_open = fixture.pair_of(Type::unit(), Type::shared(open));
        assert!(!fixture.is_known_in_the_second_part(within, &nested_open));
    }

    #[test]
    fn a_struct_that_hides_its_borrow_is_judged_whole() {
        let fixture = PartsFixture::new();
        let view = fixture.declared_type_of("viewed");
        let of = |argument: Type| Type::Named(view, vec![argument]);
        assert!(fixture.is_known_at(LoanLayer::TOP, &of(Type::unit())));
        assert!(!fixture.is_known_at(LoanLayer::TOP, &of(PartsFixture::open())));
        let known_beside_open = fixture.pair_of(PartsFixture::open(), of(Type::unit()));
        assert!(fixture.is_known_at(LoanLayer::TOP, &known_beside_open));
    }

    #[test]
    fn a_borrow_with_no_place_in_a_type_is_judged_by_the_whole_type() {
        let fixture = PartsFixture::new();
        let kept = |ty: Type| fixture.pair_of(Type::unit(), ty);
        assert!(fixture.is_known_at(LoanLayer::TOP, &kept(Type::unit())));
        assert!(!fixture.is_known_at(LoanLayer::TOP, &kept(PartsFixture::open())));
    }
}
