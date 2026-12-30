use crate::ownership::regions::store::{Store, StoredPart};
use crate::types::{MentionedGenerics, Type, TypedLambda};

pub(in crate::ownership::regions) struct GenericStores<'l> {
    lambda: &'l TypedLambda,
}

impl<'l> GenericStores<'l> {
    const REFERENCE_OF_THE_TARGET: usize = 1;

    pub(in crate::ownership::regions) fn of(lambda: &'l TypedLambda) -> Self {
        Self { lambda }
    }

    pub(in crate::ownership::regions) fn may_exist(&self) -> bool {
        self.targets().next().is_some()
    }

    pub(in crate::ownership::regions) fn positions(&self) -> Vec<Store> {
        self.targets()
            .flat_map(|(target, referent)| self.values_stored_in(target, referent))
            .collect()
    }

    fn targets(&self) -> impl Iterator<Item = (usize, &'l Type)> {
        (self.lambda.params.iter().enumerate()).filter_map(|(position, param)| match &param.ty {
            Type::Mut(_, referent) if !MentionedGenerics::of(referent).into_ids().is_empty() => {
                Some((position, &**referent))
            }
            _ => None,
        })
    }

    fn values_stored_in(&self, target: usize, referent: &Type) -> Vec<Store> {
        let generics = MentionedGenerics::of(referent).into_ids();
        (self.lambda.params.iter().enumerate())
            .filter(|(position, _)| *position != target)
            .filter(|(_, param)| generics.iter().any(|generic| param.ty.mentions(*generic)))
            .map(|(value, _)| Store {
                target,
                value,
                part: StoredPart::Whole,
                crossed_references: Self::REFERENCE_OF_THE_TARGET,
                leading_references: Self::REFERENCE_OF_THE_TARGET,
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::GenericStores;
    use crate::ownership::regions::checked_program::CheckedProgram;

    struct ReplacingFunction {
        checked: CheckedProgram,
    }

    impl ReplacingFunction {
        const NAME: &str = "replace!";
        const CALLS: &str = "
            (defn main ()
              (let (word (str \"a\") size 1)
                (replace! word (str \"b\") (str \"c\"))
                (replace! size 2 3)
                (println word size)))";

        fn of(definition: &str) -> Self {
            Self {
                checked: CheckedProgram::of(&format!("{definition}{}", Self::CALLS)),
            }
        }

        fn targets_and_values(&self) -> Vec<(usize, usize)> {
            (GenericStores::of(self.checked.lambda(Self::NAME))
                .positions()
                .iter())
            .map(|store| (store.target, store.value))
            .collect()
        }
    }

    #[test]
    fn only_a_value_of_the_changed_type_variable_is_stored() {
        let replacing =
            ReplacingFunction::of("(defn replace! (target next other) (set! target next))");
        assert_eq!(replacing.targets_and_values(), [(0, 1)]);
    }

    #[test]
    fn a_function_that_changes_no_parameter_stores_nothing() {
        let reading = ReplacingFunction::of("(defn replace! (target next other) (do))");
        assert!(reading.targets_and_values().is_empty());
    }
}
