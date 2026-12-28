use rustc_hash::FxHashSet;

use super::lender_lifetimes::LenderLifetimes;
use super::types::{LifetimeScope, RustTypes, SelfNames, TypePlace, TypePosition, TypeSpelling};
use super::unlent_parameters::UnlentParameters;
use crate::core::BindingId;
use crate::diagnostic::Diagnostic;
use crate::types::{GenericParam, Pipelines, Type, TypeLifetimes, TypedBinder};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum CapturePlan {
    Whole,
    Precise,
    Uncapturable(BindingId),
}

pub(super) struct ResultCapture<'a> {
    unlent: UnlentParameters<'a>,
    plan: CapturePlan,
    lenders_of_one_lifetime: Vec<BindingId>,
    lenders_of_own_lifetimes: Vec<BindingId>,
}

impl<'a> ResultCapture<'a> {
    const OPAQUE_TYPE: &'static str = "impl ";

    pub(super) fn of(
        unlent: UnlentParameters<'a>,
        kept: &FxHashSet<BindingId>,
        plan: CapturePlan,
    ) -> Self {
        let lending = match plan {
            CapturePlan::Uncapturable(_) => Vec::new(),
            _ => Self::lending_borrowed_parameters(&unlent),
        };
        let one_lifetime = Self::kept_elided_lenders(&lending, kept);
        let own_lifetimes = match plan {
            CapturePlan::Precise => lending
                .into_iter()
                .map(|param| param.binding)
                .filter(|binding| !one_lifetime.contains(binding))
                .collect(),
            _ => Vec::new(),
        };
        Self {
            unlent,
            plan,
            lenders_of_one_lifetime: one_lifetime,
            lenders_of_own_lifetimes: own_lifetimes,
        }
    }

    pub(super) fn parameters_beside_opaque_result<'t>(
        types: &RustTypes,
        function: &'t Type,
        scope: &LifetimeScope,
    ) -> Option<&'t [Type]> {
        let Type::Function(_, parameters, result) = function else {
            return None;
        };
        let shown_result = types.show_at(result, &TypePlace::new(TypePosition::Signature, scope));
        let opaque = shown_result.contains(Self::OPAQUE_TYPE);
        opaque.then_some(parameters.as_slice())
    }

    pub(super) fn plan(
        unlent: &UnlentParameters,
        pipelines: &Pipelines,
        parameters: &[Type],
    ) -> CapturePlan {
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

    fn kept_elided_lenders(
        lending: &[&TypedBinder],
        kept: &FxHashSet<BindingId>,
    ) -> Vec<BindingId> {
        let kept_lenders: Vec<BindingId> = lending
            .iter()
            .filter(|param| kept.contains(&param.binding))
            .filter(|param| !TypeLifetimes::of(&param.ty).names_written())
            .map(|param| param.binding)
            .collect();
        if kept_lenders.len() > 1 {
            kept_lenders
        } else {
            Vec::new()
        }
    }

    pub(super) fn lender_lifetime(
        &self,
        param: BindingId,
        lifetimes: &LenderLifetimes,
    ) -> Option<String> {
        if self.lenders_of_one_lifetime.contains(&param) {
            return Some(lifetimes.shared());
        }
        (self.lenders_of_own_lifetimes.contains(&param)).then(|| lifetimes.own())
    }

    pub(super) fn clause(
        &self,
        lifetimes: &[String],
        generics: &[GenericParam],
    ) -> Result<String, Diagnostic> {
        match self.plan {
            CapturePlan::Whole => Ok(String::new()),
            CapturePlan::Uncapturable(unlent) => Err(self.unlent.uncapturable_problem(unlent)),
            CapturePlan::Precise => {
                let captured: Vec<String> = lifetimes
                    .iter()
                    .cloned()
                    .chain(generics.iter().map(SelfNames::declared_name))
                    .collect();
                Ok(format!(" + use<{}>", captured.join(", ")))
            }
        }
    }

    fn lending_borrowed_parameters<'p>(unlent: &UnlentParameters<'p>) -> Vec<&'p TypedBinder> {
        unlent
            .parameters()
            .iter()
            .filter(|param| unlent.lends_borrow_of(param))
            .collect()
    }
}
