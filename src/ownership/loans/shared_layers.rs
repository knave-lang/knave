use super::holdings::Holdings;
use crate::types::{DeclaredTypes, Type, TypedProgram};

pub struct SharedLayers<'p> {
    program: &'p TypedProgram,
    declared: DeclaredTypes<'p>,
}

impl<'p> SharedLayers<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            declared: DeclaredTypes::new(program.declarations.types()),
        }
    }

    pub fn each_holding(&self, ty: &Type, held: Holdings) -> Holdings {
        (1..self.nested_borrows(ty)).fold(held.clone(), |layered, _| {
            held.clone().merged(layered.within())
        })
    }

    pub fn exist_in(&self, ty: &Type) -> bool {
        self.nested_borrows(ty) > 0
    }

    pub fn exist_behind(&self, referent: &Type) -> bool {
        self.nested_behind(referent) > 0
    }

    fn nested_borrows(&self, ty: &Type) -> usize {
        usize::from(self.declared.is_held_as_view(ty)) + self.nested_behind(ty)
    }

    fn nested_behind(&self, referent: &Type) -> usize {
        match referent {
            Type::Ref(_, inner) | Type::Mut(_, inner) => 1 + self.nested_behind(inner),
            Type::Named(binding, arguments) => {
                let own = usize::from(self.program.has_lifetime_parameter(*binding));
                let deepest = arguments
                    .iter()
                    .map(|argument| self.nested_borrows(argument))
                    .max();
                own + deepest.unwrap_or_default()
            }
            _ => 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::SharedLayers;
    use crate::ownership::lambda_source::LambdaSource;
    use crate::ownership::loans::holdings::Holdings;
    use crate::ownership::loans::loan_id::LoanId;

    struct LayersFixture {
        source: LambdaSource,
    }

    impl LayersFixture {
        fn new() -> Self {
            Self {
                source: LambdaSource::new(
                    "(defstruct car :make str)\n\n(defn show ((make str))\n  (local viewed (vec make))\n  (local lent (ref viewed))\n  (local paired (pair 1 lent))\n  (println (len lent) (first paired)))\n\n(defn main ()\n  (local text \"Leaf\")\n  (local makes (vec text))\n  (local shared (ref makes))\n  (local car (->car \"Leaf\"))\n  (local cars (pair 1 (ref car)))\n  (local years (vec 1))\n  (local dated (ref years))\n  (println (len shared) (:make (second cars)) (len dated)))",
                ),
            }
        }

        fn layers_of(&self, local: &str) -> usize {
            let ty = &self.source.binder(local).ty;
            SharedLayers::new(self.source.program())
                .each_holding(ty, Holdings::from(LoanId::new(1)))
                .loans()
                .count()
        }
    }

    #[test]
    fn a_loan_is_held_by_each_borrow_that_the_type_nests() {
        let fixture = LayersFixture::new();
        assert_eq!(fixture.layers_of("makes"), 1);
        assert_eq!(fixture.layers_of("shared"), 2);
        assert_eq!(fixture.layers_of("car"), 1);
        assert_eq!(fixture.layers_of("cars"), 2);
        assert_eq!(fixture.layers_of("dated"), 1);
    }

    #[test]
    fn a_text_held_as_a_view_nests_a_borrow_and_a_reference_to_text_nests_one() {
        let fixture = LayersFixture::new();
        assert_eq!(fixture.layers_of("viewed"), 1);
        assert_eq!(fixture.layers_of("lent"), 2);
        assert_eq!(fixture.layers_of("paired"), 2);
        assert_eq!(fixture.layers_of("text"), 1);
    }
}
