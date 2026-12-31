use super::InstantiationReport;
use super::given_type::GivenType;
use crate::core::BindingId;
use crate::types::instantiation::{SitedUse, StructPassage};
use crate::types::ty::GenericId;

pub(in crate::types) struct GivenTypes<'r> {
    report: &'r InstantiationReport,
}

impl<'r> GivenTypes<'r> {
    pub(in crate::types) fn new(report: &'r InstantiationReport) -> Self {
        Self { report }
    }

    pub(in crate::types) fn resolved(
        &self,
        function: BindingId,
        parameter: GenericId,
    ) -> Vec<GivenType> {
        self.with_impls(parameter, self.report.uses().sited(function, parameter))
    }

    pub(in crate::types) fn as_passed(
        &self,
        function: BindingId,
        parameter: GenericId,
    ) -> Vec<GivenType> {
        self.with_impls(parameter, self.report.uses().passed(function, parameter))
    }

    pub(in crate::types) fn passages_to(
        &self,
        parameter: GenericId,
    ) -> Vec<(GivenType, StructPassage)> {
        let to_impl = self.report.impl_arguments().passed_to(parameter).iter();
        let to_impl = to_impl.map(|(given, passed_by)| {
            let given = GivenType::by_caller(passed_by.enclosing, given);
            (given, *passed_by)
        });
        let uses = self.report.uses();
        let functions = uses.functions_over(parameter).iter();
        let used = functions.flat_map(|function| uses.passed(*function, parameter));
        to_impl
            .chain(used.map(|used| (Self::given_in(&used), used.passage())))
            .collect()
    }

    fn with_impls(&self, parameter: GenericId, uses: Vec<SitedUse>) -> Vec<GivenType> {
        let mut given = self.given_to_impl_structs_first(parameter);
        given.extend(uses.iter().map(Self::given_in));
        given
    }

    fn given_to_impl_structs_first(&self, parameter: GenericId) -> Vec<GivenType> {
        let definitions = self.report.generic_definitions();
        let given = self.report.impl_arguments().given_to(parameter).iter();
        let (structs, others): (Vec<_>, Vec<_>) = given
            .map(|given| GivenType::by_caller_over(given, |over| definitions.definition_over(over)))
            .partition(|given| matches!(given, GivenType::Struct(..)));
        structs.into_iter().chain(others).collect()
    }

    fn given_in(used: &SitedUse) -> GivenType {
        let given = used.passed.as_ref();
        given.map_or(GivenType::Other, |given| {
            GivenType::by_caller(used.enclosing, given)
        })
    }
}
