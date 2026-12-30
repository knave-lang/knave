use rustc_hash::FxHashSet;

use super::lender::Lender;
use super::lent_parameters::LentParameters;
use super::parameter_place::ParameterPlace;
use crate::core::BindingId;

pub struct LentParameterSearch<'s> {
    parameters: &'s LentParameters<'s>,
    followed: FxHashSet<BindingId>,
    lenders: Vec<Lender>,
}

impl<'s> LentParameterSearch<'s> {
    pub fn new(parameters: &'s LentParameters<'s>) -> Self {
        Self {
            parameters,
            followed: FxHashSet::default(),
            lenders: Vec::new(),
        }
    }

    pub fn lenders_of(mut self, parameter: BindingId) -> Vec<Lender> {
        match self.follow(parameter) {
            Some(()) => self.lenders,
            None => Vec::new(),
        }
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
        self.record(parameter, functions)?;
        (definitions.into_iter())
            .try_for_each(|taker| self.follow(self.parameters.parameter_at(taker)?))
    }

    fn record(&mut self, parameter: BindingId, takers: Vec<ParameterPlace>) -> Option<()> {
        if takers.is_empty() {
            return Some(());
        }
        let function = self.parameters.place(parameter)?.function;
        self.parameters.is_called(function).then(|| {
            self.lenders.push(Lender {
                parameter,
                takers: takers.into_iter().collect(),
            });
        })
    }
}
