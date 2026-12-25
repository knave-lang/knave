use rustc_hash::FxHashSet;

use super::covered_functions::CoveredFunctions;
use super::parameter_ties::ParameterTies;
use super::reference_flows::ReferenceFlows;
use super::stored_arguments::Store;
use crate::core::BindingId;
use crate::types::{
    ParameterRole, Regions, ResultRegions, TypeLifetimes, TypedBinder, TypedLambda, TypedProgram,
};

pub(super) struct TiedParameters<'a> {
    program: &'a TypedProgram,
    functions: &'a CoveredFunctions<'a>,
    regions: &'a Regions,
    lending_content_alone: FxHashSet<BindingId>,
}

impl<'a> TiedParameters<'a> {
    pub(super) fn new(
        program: &'a TypedProgram,
        functions: &'a CoveredFunctions<'a>,
        regions: &'a Regions,
    ) -> Self {
        Self {
            program,
            functions,
            regions,
            lending_content_alone: FxHashSet::default(),
        }
    }

    pub(super) fn lending_content_alone(mut self) -> FxHashSet<BindingId> {
        let assumed: Vec<(&TypedLambda, FxHashSet<BindingId>)> = (self.functions.definitions())
            .filter_map(|definition| definition.value.lambda_value())
            .map(|lambda| (lambda, self.assumed_in(lambda)))
            .filter(|(_, parameters)| !parameters.is_empty())
            .collect();
        for (_, parameters) in &assumed {
            self.lending_content_alone.extend(parameters);
        }
        while self.tie_lent_references(&assumed) {}
        self.lending_content_alone
    }

    fn assumed_in(&self, lambda: &TypedLambda) -> FxHashSet<BindingId> {
        let referring: Vec<BindingId> = (lambda.params.iter())
            .filter(|parameter| self.refers_to_a_borrow(parameter))
            .map(|parameter| parameter.binding)
            .collect();
        if referring.is_empty() {
            return FxHashSet::default();
        }
        let sharing = ResultRegions::of(self.regions, lambda).sharing();
        let reassigned = self.regions.of(ParameterRole::Reassigned, lambda);
        (referring.into_iter())
            .filter(|parameter| sharing.contains(parameter) && !reassigned.contains(parameter))
            .collect()
    }

    fn refers_to_a_borrow(&self, parameter: &TypedBinder) -> bool {
        parameter.ty.is_reference()
            && self.program.type_holds_borrow(parameter.ty.referent())
            && !TypeLifetimes::of(&parameter.ty).names_written()
    }

    fn tie_lent_references(&mut self, assumed: &[(&TypedLambda, FxHashSet<BindingId>)]) -> bool {
        let known = self.lending_content_alone.len();
        for (lambda, parameters) in assumed {
            let open: FxHashSet<BindingId> = (parameters
                .intersection(&self.lending_content_alone)
                .copied())
            .collect();
            for lent in ReferenceFlows::out_of(self, &open, lambda) {
                self.lending_content_alone.remove(&lent);
            }
        }
        self.lending_content_alone.len() < known
    }

    fn parameter(&self, function: BindingId, position: usize) -> Option<&'a TypedBinder> {
        self.functions.lambda(function)?.params.get(position)
    }
}

impl ParameterTies for TiedParameters<'_> {
    fn program(&self) -> &TypedProgram {
        self.program
    }

    fn know(&self, function: BindingId) -> bool {
        self.functions.lambda(function).is_some()
    }

    fn may_return(&self, function: BindingId, position: usize) -> bool {
        self.functions.lambda(function).is_none_or(|lambda| {
            let parameter = &lambda.params[position];
            !parameter.ty.is_reference()
                || (ResultRegions::of(self.regions, lambda).sharing()).contains(&parameter.binding)
        })
    }

    fn lends_content_alone(&self, function: BindingId, position: usize) -> bool {
        self.parameter(function, position)
            .is_some_and(|parameter| self.lending_content_alone.contains(&parameter.binding))
    }

    fn stores_of(&self, function: BindingId) -> Vec<Store> {
        let Some(lambda) = self.functions.lambda(function) else {
            return Vec::new();
        };
        let stored = self.regions.stored(lambda);
        let positions_in = |parameters: &FxHashSet<BindingId>| -> Vec<usize> {
            (lambda.params.iter().enumerate())
                .filter(|(_, parameter)| parameters.contains(&parameter.binding))
                .map(|(position, _)| position)
                .collect()
        };
        let values = positions_in(&stored.values);
        (positions_in(&stored.targets).into_iter())
            .flat_map(|target| {
                values.iter().map(move |value| Store {
                    target,
                    value: *value,
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::super::checked_program::CheckedProgram;
    use crate::types::ParameterRole;

    struct TiesFixture {
        checked: CheckedProgram,
    }

    impl TiesFixture {
        fn of(definitions: &str) -> Self {
            Self {
                checked: CheckedProgram::of(&format!(
                    "{definitions}
                     (defn main ()
                       (let (option (some \"a\"))
                         (prn (probe! option (some \"b\") 1))))"
                )),
            }
        }

        fn lending_content_alone(&self, function: &str) -> Vec<&str> {
            let lambda = self.checked.lambda(function);
            let regions = &self.checked.program().ownership.regions;
            let alone = regions.of(ParameterRole::LendsContentAlone, lambda);
            self.checked.parameter_names(lambda, &alone)
        }
    }

    #[test]
    fn a_returned_copy_of_held_text_lends_only_that_text() {
        let ties = TiesFixture::of(
            "(type text-of (fn ((ref (option (ref str)))) (ref str)))
             (defn text-of (held) (match held ((some text) text) (none \"none\")))
             (defn probe! (place next _) (set! place next) (text-of place))",
        );
        assert_eq!(ties.lending_content_alone("text-of"), ["held"]);
        assert_eq!(ties.lending_content_alone("probe!"), ["place"]);
    }

    #[test]
    fn a_returned_borrow_lends_the_parameter() {
        let ties = TiesFixture::of("(defn probe! (place next _) (set! place next) (ref place))");
        assert!(ties.lending_content_alone("probe!").is_empty());
    }

    #[test]
    fn a_borrow_that_a_later_callee_returns_lends_the_parameter_of_each_caller() {
        let ties = TiesFixture::of(
            "(defn probe! (place next rounds)
               (set! place next)
               (if (> rounds 0) (again! place next (- rounds 1)) (ref place)))
             (defn again! (place next rounds)
               (set! place next)
               (probe! place next rounds))",
        );
        assert!(ties.lending_content_alone("probe!").is_empty());
        assert!(ties.lending_content_alone("again!").is_empty());
    }
}
