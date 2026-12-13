use super::types::{LifetimeScope, RustTypes, TypePosition};
use super::unlent_parameters::UnlentParameters;
use crate::core::BindingId;
use crate::diagnostic::Diagnostic;
use crate::types::{GenericParam, Pipelines, Type, TypeLifetimes, TypedBinder};

#[derive(Clone, Copy, PartialEq, Eq)]
enum CapturePlan {
    Plain,
    Whole,
    Precise,
    Uncapturable(BindingId),
}

pub(super) struct ResultCapture<'a> {
    unlent: UnlentParameters<'a>,
    plan: CapturePlan,
}

impl<'a> ResultCapture<'a> {
    const OPAQUE_TYPE: &'static str = "impl ";

    pub(super) fn of(
        unlent: UnlentParameters<'a>,
        pipelines: &Pipelines,
        parameters_beside_opaque_result: Option<&[Type]>,
    ) -> Self {
        let plan = parameters_beside_opaque_result.map_or(CapturePlan::Plain, |parameters| {
            Self::plan(&unlent, pipelines, parameters)
        });
        Self { unlent, plan }
    }

    pub(super) fn parameters_beside_opaque_result<'t>(
        types: &RustTypes,
        function: &'t Type,
        scope: &LifetimeScope,
    ) -> Option<&'t [Type]> {
        let Type::Function(_, parameters, result) = function else {
            return None;
        };
        let shown_result = types.show_in(result, TypePosition::Signature, scope);
        let opaque = !RustTypes::is_unit(result) && shown_result.contains(Self::OPAQUE_TYPE);
        opaque.then_some(parameters.as_slice())
    }

    fn plan(unlent: &UnlentParameters, pipelines: &Pipelines, parameters: &[Type]) -> CapturePlan {
        if unlent.is_empty() {
            return CapturePlan::Whole;
        }
        if !pipelines.has_an_impl_parameter(parameters) {
            return CapturePlan::Precise;
        }
        unlent
            .uncapturable()
            .map_or(CapturePlan::Whole, CapturePlan::Uncapturable)
    }

    pub(super) fn named_lenders(&self) -> Vec<BindingId> {
        let lending = self.lending_borrowed_parameters();
        let named = match self.plan {
            CapturePlan::Precise => lending,
            CapturePlan::Whole => self.kept_elided_lenders_of_one_lifetime(lending),
            _ => Vec::new(),
        };
        named.into_iter().map(|param| param.binding).collect()
    }

    fn kept_elided_lenders_of_one_lifetime<'p>(
        &self,
        lending: Vec<&'p TypedBinder>,
    ) -> Vec<&'p TypedBinder> {
        let elided: Vec<&TypedBinder> = lending
            .into_iter()
            .filter(|param| self.unlent.is_kept_by_result(param))
            .filter(|param| !TypeLifetimes::of(&param.ty).names_written())
            .collect();
        if elided.len() > 1 { elided } else { Vec::new() }
    }

    pub(super) fn clause(
        &self,
        lifetimes: &[String],
        generics: &[GenericParam],
    ) -> Result<String, Diagnostic> {
        match self.plan {
            CapturePlan::Plain | CapturePlan::Whole => Ok(String::new()),
            CapturePlan::Uncapturable(unlent) => Err(self.unlent.uncapturable_problem(unlent)),
            CapturePlan::Precise => {
                let captured: Vec<String> = lifetimes
                    .iter()
                    .cloned()
                    .chain(generics.iter().map(RustTypes::generic_name))
                    .collect();
                Ok(format!(" + use<{}>", captured.join(", ")))
            }
        }
    }

    fn lending_borrowed_parameters(&self) -> Vec<&'a TypedBinder> {
        self.unlent
            .parameters()
            .iter()
            .filter(|param| self.unlent.lends_borrow_of(param))
            .collect()
    }
}
