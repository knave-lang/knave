use rustc_hash::{FxHashMap, FxHashSet};

use super::parameter_ties::ParameterTies;
use super::reference_flows::ReferenceFlows;
use super::stored_arguments::Store;
use crate::core::BindingId;
use crate::types::{
    ParameterRole, Regions, ResultRegions, Type, TypeLifetimes, TypedBinder, TypedLambda,
    TypedProgram,
};

struct TiedParameter {
    binding: BindingId,
    is_reference: bool,
    may_receive: bool,
    lends_content_alone: bool,
}

pub(super) struct TiedParameters<'a> {
    program: &'a TypedProgram,
    functions: FxHashMap<BindingId, (&'a TypedLambda, Vec<TiedParameter>)>,
    sharing: FxHashSet<BindingId>,
}

impl<'a> TiedParameters<'a> {
    pub(super) fn record(
        program: &'a TypedProgram,
        functions: &[(BindingId, &'a TypedLambda)],
        regions: &mut Regions,
    ) {
        let mut tied = Self {
            program,
            functions: FxHashMap::default(),
            sharing: FxHashSet::default(),
        };
        if tied.may_lend_content_in(functions) {
            for (function, lambda) in functions {
                tied.assume_content_alone(*function, lambda, regions);
            }
            while tied.tie_lent_references() {}
        }
        tied.write(functions, regions);
    }

    fn may_lend_content_in(&self, functions: &[(BindingId, &TypedLambda)]) -> bool {
        (functions.iter())
            .any(|(_, lambda)| (lambda.params.iter()).any(|param| self.refers_to_a_borrow(param)))
    }

    fn write(&self, functions: &[(BindingId, &TypedLambda)], regions: &mut Regions) {
        for (function, lambda) in functions {
            let alone = (self.parameters(*function).iter())
                .filter(|parameter| parameter.lends_content_alone)
                .map(|parameter| parameter.binding)
                .collect();
            regions.record(ParameterRole::LendsContentAlone, *lambda, alone);
        }
    }

    fn may_receive(&self, parameter: &TiedParameter) -> bool {
        parameter.may_receive && self.sharing.contains(&parameter.binding)
    }

    fn is_tied(&self, parameter: &TiedParameter) -> bool {
        self.sharing.contains(&parameter.binding) && !parameter.lends_content_alone
    }

    fn parameters(&self, function: BindingId) -> &[TiedParameter] {
        self.functions
            .get(&function)
            .map_or(&[], |(_, parameters)| parameters.as_slice())
    }

    fn assume_content_alone(
        &mut self,
        function: BindingId,
        lambda: &'a TypedLambda,
        regions: &Regions,
    ) {
        if !lambda.params.iter().any(|param| param.ty.is_reference()) {
            self.functions.insert(function, (lambda, Vec::new()));
            return;
        }
        let sharing = ResultRegions::of(regions, lambda).sharing();
        let reassigned = regions.of(ParameterRole::Reassigned, lambda);
        let parameters = lambda
            .params
            .iter()
            .map(|parameter| {
                let may_receive = self.may_receive_a_borrow(parameter);
                TiedParameter {
                    binding: parameter.binding,
                    is_reference: parameter.ty.is_reference(),
                    may_receive,
                    lends_content_alone: self.refers_to_a_borrow(parameter)
                        && sharing.contains(&parameter.binding)
                        && !reassigned.contains(&parameter.binding)
                        && !TypeLifetimes::of(&parameter.ty).names_written(),
                }
            })
            .collect();
        self.sharing.extend(sharing);
        self.functions.insert(function, (lambda, parameters));
    }

    fn refers_to_a_borrow(&self, parameter: &TypedBinder) -> bool {
        parameter.ty.is_reference() && self.program.type_holds_borrow(parameter.ty.referent())
    }

    fn may_receive_a_borrow(&self, parameter: &TypedBinder) -> bool {
        matches!(&parameter.ty, Type::Mut(_, referent) if self.program.type_holds_borrow(referent))
    }

    fn tie_lent_references(&mut self) -> bool {
        let lent: FxHashSet<BindingId> = self
            .functions
            .values()
            .flat_map(|(lambda, parameters)| self.lent_by(lambda, parameters))
            .collect();
        for (_, parameters) in self.functions.values_mut() {
            for parameter in parameters {
                parameter.lends_content_alone &= !lent.contains(&parameter.binding);
            }
        }
        !lent.is_empty()
    }

    fn lent_by(&self, lambda: &TypedLambda, parameters: &[TiedParameter]) -> FxHashSet<BindingId> {
        let open: FxHashSet<BindingId> = parameters
            .iter()
            .filter(|parameter| parameter.lends_content_alone)
            .map(|parameter| parameter.binding)
            .collect();
        if open.is_empty() {
            return open;
        }
        ReferenceFlows::out_of(self, &open, lambda)
    }
}

impl ParameterTies for TiedParameters<'_> {
    fn program(&self) -> &TypedProgram {
        self.program
    }

    fn know(&self, function: BindingId) -> bool {
        self.functions.contains_key(&function)
    }

    fn may_return(&self, function: BindingId, position: usize) -> bool {
        self.parameters(function)
            .get(position)
            .is_none_or(|parameter| !parameter.is_reference || self.is_tied(parameter))
    }

    fn stores_of(&self, function: BindingId) -> Vec<Store> {
        let parameters = self.parameters(function);
        let positions = 0..parameters.len();
        positions
            .clone()
            .filter(|target| self.may_receive(&parameters[*target]))
            .flat_map(|target| {
                positions
                    .clone()
                    .filter(move |value| *value != target && self.is_tied(&parameters[*value]))
                    .map(move |value| Store { target, value })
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
