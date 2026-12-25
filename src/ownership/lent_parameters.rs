use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::types::{
    LifetimeTies, ParameterRole, ResultRegions, Type, TypeLifetimes, TypedLambda, TypedProgram,
};

pub struct LentParameters<'p> {
    pub program: &'p TypedProgram,
    pub lambda: &'p TypedLambda,
    pub result: &'p Type,
}

impl<'p> LentParameters<'p> {
    pub fn positions(&self) -> Vec<usize> {
        let mut lent = self.of_the_record();
        if lent.is_empty() || !self.are_left_to_the_record() {
            lent.extend(self.of_the_signature());
        }
        lent
    }

    pub fn are_guessed(&self) -> bool {
        self.are_left_to_the_record() && self.of_the_record().is_empty()
    }

    fn of_the_record(&self) -> Vec<usize> {
        let flows = self
            .program
            .ownership
            .regions
            .of(ParameterRole::FlowsToResult, self.lambda);
        let sharing = self.sharing_while_borrowing();
        self.lambda
            .params
            .iter()
            .enumerate()
            .filter(|(_, parameter)| {
                flows.contains(&parameter.binding)
                    || (sharing.contains(&parameter.binding)
                        && self.program.type_holds_borrow(&parameter.ty))
            })
            .map(|(position, _)| position)
            .collect()
    }

    fn sharing_while_borrowing(&self) -> FxHashSet<BindingId> {
        if self.program.type_holds_borrow(self.result) {
            let regions = self.regions();
            let store_only = regions.store_only_targets();
            let mut sharing = regions.sharing();
            sharing.retain(|binding| !store_only.contains(binding));
            sharing
        } else {
            FxHashSet::default()
        }
    }

    pub fn of_the_signature(&self) -> Vec<usize> {
        let lending = self.lending_parameters();
        let types: Vec<&Type> = lending.iter().map(|(_, ty)| *ty).collect();
        LifetimeTies::lent_positions(&types, self.result)
            .unwrap_or_default()
            .into_iter()
            .map(|index| lending[index].0)
            .collect()
    }

    fn are_left_to_the_record(&self) -> bool {
        !TypeLifetimes::of(self.result).names_written()
            && (self.lending_parameters().into_iter())
                .any(|(_, parameter)| self.hides_a_lifetime(parameter))
    }

    fn lending_parameters(&self) -> Vec<(usize, &'p Type)> {
        self.regions()
            .lending_positions()
            .into_iter()
            .map(|position| (position, &self.lambda.params[position].ty))
            .collect()
    }

    fn hides_a_lifetime(&self, ty: &Type) -> bool {
        match ty {
            Type::Named(named, _) if self.program.has_lifetime_parameter(*named) => true,
            _ => ty
                .parts()
                .into_iter()
                .any(|part| self.hides_a_lifetime(part)),
        }
    }

    fn regions(&self) -> ResultRegions<'p, TypedLambda> {
        ResultRegions::of(&self.program.ownership.regions, self.lambda)
    }
}
