use super::holdings::Holdings;
use crate::types::{Type, TypedProgram};

pub struct SharedLayers<'p> {
    program: &'p TypedProgram,
}

impl<'p> SharedLayers<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self { program }
    }

    pub fn each_holding(&self, ty: &Type, held: Holdings) -> Holdings {
        (1..self.nested_borrows(ty)).fold(held.clone(), |layered, _| {
            held.clone().merged(layered.within())
        })
    }

    fn nested_borrows(&self, ty: &Type) -> usize {
        match ty {
            Type::Ref(_, inner) | Type::Mut(_, inner) => 1 + self.nested_borrows(inner),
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
                    "(defstruct car :make str)\n\n(defn main ()\n  (local makes (vec \"Leaf\"))\n  (local shared (ref makes))\n  (local car (->car \"Leaf\"))\n  (local cars (pair 1 (ref car)))\n  (local years (vec 1))\n  (local dated (ref years))\n  (println (len shared) (:make (second cars)) (len dated)))",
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
}
