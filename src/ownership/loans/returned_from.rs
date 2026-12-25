use std::borrow::Cow;
use std::rc::Rc;

use super::absorbed_loans::AbsorbedLoans;
use super::certainty::Certainty;
use super::layer_change::LayerChange;
use super::layer_marks::LayerMarks;
use super::lent_lifetimes::LentLifetimes;
use super::lent_positions::LentPositions;
use super::loan_depth::LoanDepth;
use super::loan_layer::LoanLayer;
use super::loan_shape::LoanShape;
use super::loan_shapes::LoanShapes;
use super::located_shapes::LocatedShapes;
use super::outliving_lifetimes::OutlivingLifetimes;
use super::unplaced_loans::UnplacedLoans;
use super::view_references::ViewReferences;
use crate::types::{GenericId, Lifetime, Type};

#[derive(Clone)]
pub struct ReturnedFrom<'w> {
    pub function: Rc<Cow<'w, Type>>,
    pub position: usize,
    pub argument: &'w Type,
    pub result: &'w Type,
    pub passed: PassedPart,
    pub unnamed: UnnamedLoans,
    pub holder: ResultHolder,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PassedPart {
    Held,
    Lent,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum UnnamedLoans {
    Kept,
    KeptBeneath,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ResultHolder {
    Value,
    Iterator,
    Items,
}

impl ResultHolder {
    fn keeps_an_unnamed_lifetime(self) -> bool {
        self != Self::Items
    }

    fn keeps_an_unnamed_generic(self) -> bool {
        self == Self::Iterator
    }
}

impl LayerChange for ReturnedFrom<'_> {
    fn change(&self, layer: LoanLayer, shapes: &LoanShapes<'_>) -> Vec<LoanLayer> {
        self.returned(layer, shapes).unwrap_or_else(|| {
            let unnamed = self.unnamed(LoanLayer::from(layer.depths()));
            let marks = self.marks_of_an_unplaced_loan(layer, shapes);
            unnamed.map(|kept| kept & marks).into_iter().collect()
        })
    }
}

impl ReturnedFrom<'_> {
    fn marks_of_an_unplaced_loan(&self, layer: LoanLayer, shapes: &LoanShapes<'_>) -> LayerMarks {
        let unplaced = UnplacedLoans::new(shapes.program());
        let is_known = self.holder == ResultHolder::Iterator
            || self.passed == PassedPart::Lent
            || self.lends_the_argument(layer, shapes)
            || unplaced.share_the_lifetime_of(self.argument);
        if is_known {
            LayerMarks::NONE
        } else {
            LayerMarks::from(Certainty::Possible) & unplaced.reach_a_part_of(self.argument)
        }
    }

    fn lends_the_argument(&self, layer: LoanLayer, shapes: &LoanShapes<'_>) -> bool {
        let takes_a_reference = self
            .function
            .parameters()
            .and_then(|parameters| parameters.get(self.position))
            .is_some_and(Type::is_reference);
        let is_lent_by_the_call = self.argument.is_reference() && !takes_a_reference;
        let holds_no_loan = !shapes.program().type_holds_borrow(self.argument);
        layer.depths().contains(LoanDepth::TOP) && (is_lent_by_the_call || holds_no_loan)
    }

    fn returned(&self, layer: LoanLayer, shapes: &LoanShapes<'_>) -> Option<Vec<LoanLayer>> {
        let Type::Function(_, parameters, result) = self.function.as_ref().as_ref() else {
            return None;
        };
        let parameter = parameters.get(self.position)?;
        let outliving = OutlivingLifetimes::eliding(Lifetime::Elided, shapes.parts())
            .within(parameters.iter().chain([result.as_ref()]));
        let absorbed: Vec<AbsorbedLoans<'_>> = LocatedShapes::new(shapes)
            .of(layer, self.argument)?
            .iter()
            .map(|shape| {
                AbsorbedLoans::eliding(Lifetime::Elided, shapes.parts()).of(parameter, shape)
            })
            .collect::<Option<_>>()?;
        let unnamed = self.unnamed(LoanLayer::from(layer.depths()));
        let returned = absorbed.iter().flat_map(|absorbed| {
            let lifetimes = self
                .named_by_lifetimes(absorbed.lifetimes_kept_by(&outliving), shapes)
                .map(|named| named.or(unnamed.filter(|_| self.holder.keeps_an_unnamed_lifetime())));
            let generics = self
                .named_by_generics(absorbed.generics(), shapes)
                .map(|named| named.or(unnamed.filter(|_| self.holder.keeps_an_unnamed_generic())));
            lifetimes.chain(generics).flatten()
        });
        Some(returned.collect())
    }

    fn named_by_lifetimes(
        &self,
        lifetimes: Vec<Lifetime>,
        shapes: &LoanShapes<'_>,
    ) -> impl Iterator<Item = Option<LoanLayer>> {
        lifetimes.into_iter().map(|lifetime| {
            let lent = LentLifetimes::Only(lifetime);
            let named = self.named(&LentPositions::of_lifetimes(lent, Lifetime::Elided), shapes)?;
            Some(if self.lends_only_views(lifetime, shapes) {
                named & Certainty::Possible
            } else {
                named
            })
        })
    }

    fn lends_only_views(&self, lifetime: Lifetime, shapes: &LoanShapes<'_>) -> bool {
        self.declared_result().is_some_and(|declared| {
            ViewReferences::lent_by(lifetime, shapes.parts())
                .are_all_that_hold_it(declared, self.result)
        })
    }

    fn declared_result(&self) -> Option<&Type> {
        match self.function.as_ref().as_ref() {
            Type::Function(_, _, result) => Some(result),
            _ => None,
        }
    }

    fn named_by_generics(
        &self,
        generics: &[(GenericId, LoanShape)],
        shapes: &LoanShapes<'_>,
    ) -> impl Iterator<Item = Option<LoanLayer>> {
        generics.iter().map(|(generic, shape)| {
            self.named(&LentPositions::of_generic(*generic, shape.clone()), shapes)
        })
    }

    fn named(&self, lent: &LentPositions, shapes: &LoanShapes<'_>) -> Option<LoanLayer> {
        shapes.layer_of(shapes.of_type(self.declared_result()?, lent))
    }

    fn unnamed(&self, layer: LoanLayer) -> Option<LoanLayer> {
        match self.unnamed {
            UnnamedLoans::Kept => Some(layer),
            UnnamedLoans::KeptBeneath => layer.shifted(-1),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::borrow::Cow;
    use std::rc::Rc;

    use super::{PassedPart, ResultHolder, ReturnedFrom, UnnamedLoans};
    use crate::ownership::lambda_source::LambdaSource;
    use crate::ownership::loans::certainty::Certainty;
    use crate::ownership::loans::layer_change::LayerChange;
    use crate::ownership::loans::layer_marks::LayerMarks;
    use crate::ownership::loans::loan_depth::LoanDepth;
    use crate::ownership::loans::loan_layer::LoanLayer;
    use crate::ownership::loans::loan_shapes::LoanShapes;
    use crate::types::{ClosureKind, Type};

    struct UnplacedFixture {
        source: LambdaSource,
    }

    impl UnplacedFixture {
        fn new() -> Self {
            Self {
                source: LambdaSource::new(
                    r#"(defn main ()
                      (local count 1)
                      (local borrow (ref count))
                      (local parts (pair borrow borrow))
                      (println 1))"#,
                ),
            }
        }

        fn returned<'w>(&'w self, parameter: &str, argument: &str) -> ReturnedFrom<'w> {
            let count = self.source.bound("count").ty.clone();
            let parameter = self.source.bound(parameter).ty.clone();
            let function = Type::Function(ClosureKind::Fn, vec![parameter], Box::new(count));
            ReturnedFrom {
                function: Rc::new(Cow::Owned(function)),
                position: 0,
                argument: &self.source.bound(argument).ty,
                result: &self.source.bound("count").ty,
                passed: PassedPart::Held,
                unnamed: UnnamedLoans::Kept,
                holder: ResultHolder::Value,
            }
        }

        fn certainty(&self, returned: &ReturnedFrom<'_>, depth: usize) -> Certainty {
            let shapes = LoanShapes::new(self.source.program());
            let layer = LoanLayer::from(LoanDepth::at(depth));
            let layers = returned.change(layer, &shapes);
            assert_eq!(layers.len(), 1);
            LayerMarks::from(layers[0]).certainty
        }
    }

    #[test]
    fn a_result_only_possibly_holds_an_unplaced_loan() {
        let fixture = UnplacedFixture::new();
        let returned = fixture.returned("count", "count");
        assert_eq!(fixture.certainty(&returned, 1), Certainty::Possible);
    }

    #[test]
    fn an_unplaced_loan_of_an_argument_with_several_parts_is_in_one_of_them() {
        let fixture = UnplacedFixture::new();
        let returned = fixture.returned("count", "parts");
        let in_a_part = Certainty::InOneOfSeveralParts;
        assert_eq!(fixture.certainty(&returned, 1), in_a_part);
    }

    #[test]
    fn an_iterator_holds_an_unplaced_loan_of_its_source() {
        let fixture = UnplacedFixture::new();
        let returned = ReturnedFrom {
            holder: ResultHolder::Iterator,
            ..fixture.returned("count", "count")
        };
        assert_eq!(fixture.certainty(&returned, 1), Certainty::Certain);
    }

    #[test]
    fn a_result_holds_the_unplaced_loan_of_a_lent_argument() {
        let fixture = UnplacedFixture::new();
        let returned = ReturnedFrom {
            passed: PassedPart::Lent,
            ..fixture.returned("count", "count")
        };
        assert_eq!(fixture.certainty(&returned, 1), Certainty::Certain);
    }

    #[test]
    fn a_result_holds_the_unplaced_loan_of_a_reference_that_the_call_lends() {
        let fixture = UnplacedFixture::new();
        let returned = fixture.returned("count", "borrow");
        assert_eq!(fixture.certainty(&returned, 0), Certainty::Certain);
    }
}
