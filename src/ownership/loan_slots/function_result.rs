use crate::types::{Type, TypeLifetimes, TypedDefinition, TypedLambda};

pub struct FunctionResult<'d> {
    definition: &'d TypedDefinition,
}

impl<'d> FunctionResult<'d> {
    pub fn of(definition: &'d TypedDefinition) -> Self {
        Self { definition }
    }

    pub fn tying(&self, lambda: &'d TypedLambda) -> Option<&'d Type> {
        (self.written()).or_else(|| lambda.body.tail().map(|tail| &tail.ty))
    }

    pub fn written(&self) -> Option<&'d Type> {
        let Type::Function(_, _, result) = &self.definition.value.ty else {
            return None;
        };
        TypeLifetimes::of(result)
            .names_written()
            .then_some(result.as_ref())
    }
}

#[cfg(test)]
mod tests {
    use super::FunctionResult;
    use crate::ownership::lambda_source::LambdaSource;
    use crate::types::{Type, TypedDefinition};

    struct ResultFixture {
        source: LambdaSource,
    }

    impl ResultFixture {
        fn new(signature: &str) -> Self {
            Self {
                source: LambdaSource::new(&format!(
                    "{signature}(defn kept (a) (local v (vec a)) (deref (at v 0)))\n(defn main () (println (kept \"a\")))"
                )),
            }
        }

        fn definition(&self) -> &TypedDefinition {
            (self.source.program().modules.iter())
                .flat_map(|module| &module.definitions)
                .find(|definition| {
                    definition
                        .with_lambda()
                        .is_some_and(|(_, lambda)| lambda.params.len() == 1)
                })
                .expect("the source defines `kept`")
        }

        fn tying_result_is_the_declared_one(&self) -> bool {
            let (definition, lambda) =
                (self.definition().with_lambda()).expect("`kept` is a function");
            let Type::Function(_, _, declared) = &definition.value.ty else {
                return false;
            };
            (FunctionResult::of(definition).tying(lambda))
                .is_some_and(|tying| std::ptr::eq(tying, declared.as_ref()))
        }
    }

    #[test]
    fn only_a_result_that_names_a_lifetime_ties_as_it_is_written() {
        let named = "(type kept (where ('a) (fn ((ref 'a str)) (ref 'a str))))\n";
        assert!(ResultFixture::new(named).tying_result_is_the_declared_one());
        assert!(!ResultFixture::new("").tying_result_is_the_declared_one());
    }
}
