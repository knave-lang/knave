use rustc_hash::FxHashSet;

use super::lent_parameter::{Lender, LentParameter};
use super::lent_parameters::LentParameters;
use super::parameter_place::ParameterPlace;
use super::taken_mode::TakenMode;
use crate::core::BindingId;
use crate::ownership::named_callee::NamedCallee;
use crate::types::TypedExpr;

pub struct LentParameterSearch<'s> {
    parameters: &'s LentParameters<'s>,
    followed: FxHashSet<BindingId>,
    followed_functions: FxHashSet<ParameterPlace>,
    modes: Vec<TakenMode>,
    lenders: Vec<Lender>,
}

impl<'s> LentParameterSearch<'s> {
    pub fn new(parameters: &'s LentParameters<'s>) -> Self {
        Self {
            parameters,
            followed: FxHashSet::default(),
            followed_functions: FxHashSet::default(),
            modes: Vec::new(),
            lenders: Vec::new(),
        }
    }

    pub fn of(mut self, parameter: BindingId) -> Option<LentParameter> {
        self.follow(parameter)?;
        let taking_functions = (self.followed_functions.iter())
            .map(|taker| taker.function)
            .collect();
        Some(LentParameter::new(
            self.modes,
            self.lenders,
            taking_functions,
        ))
    }

    fn follow(&mut self, parameter: BindingId) -> Option<()> {
        if !self.followed.insert(parameter) {
            return Some(());
        }
        let takers = self.parameters.owning_takers(parameter)?;
        if takers.is_empty() {
            return None;
        }
        let (functions, definitions): (Vec<_>, Vec<_>) =
            (takers.into_iter()).partition(|taker| self.parameters.place(taker.function).is_some());
        self.follow_functions(parameter, &functions)?;
        (definitions.into_iter()).try_for_each(|taker| self.follow_definition(taker))
    }

    fn follow_functions(&mut self, parameter: BindingId, takers: &[ParameterPlace]) -> Option<()> {
        (takers.iter()).try_for_each(|taker| self.follow_function_parameter(*taker))?;
        if !takers.is_empty() {
            self.lenders.push(Lender {
                parameter,
                takers: takers.iter().copied().collect(),
            });
        }
        Some(())
    }

    fn follow_definition(&mut self, taker: ParameterPlace) -> Option<()> {
        self.follow(self.parameters.parameter_at(taker)?)
    }

    fn follow_function_parameter(&mut self, taker: ParameterPlace) -> Option<()> {
        if !self.followed_functions.insert(taker) {
            return Some(());
        }
        let holder = self.parameters.place(taker.function)?;
        (self.parameters.calls_of(holder.function).iter())
            .filter_map(|arguments| arguments.get(holder.position))
            .try_for_each(|function| self.follow_given(&function.value, taker.position))
    }

    fn follow_given(&mut self, given: &TypedExpr, position: usize) -> Option<()> {
        let passed_on =
            NamedCallee::of(given).filter(|name| self.parameters.place(*name).is_some());
        if let Some(function) = passed_on {
            return self.follow_function_parameter(ParameterPlace { function, position });
        }
        self.modes
            .push(self.parameters.mode_taken_by(given, position)?);
        Some(())
    }
}
