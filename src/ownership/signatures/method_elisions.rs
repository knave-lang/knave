use std::rc::Rc;

use rustc_hash::{FxHashMap, FxHashSet};

use super::implemented_methods::ImplementedMethods;
use super::signature_borrows::SignatureBorrows;
use crate::core::BindingId;
use crate::types::{
    DefinitionTable, MethodLifetimes, ParameterRole, ReceiverKind, Regions, TraitMethodLifetimes,
    Type, TypedExprKind, TypedLambda, TypedProgram, TypedTraitMethod,
};

type TraitMethodKey<'a> = (BindingId, &'a str);

pub struct MethodElisions<'a> {
    program: &'a TypedProgram,
    definitions: &'a DefinitionTable<'a>,
    regions: &'a Regions,
}

impl<'a> MethodElisions<'a> {
    pub fn new(
        program: &'a TypedProgram,
        definitions: &'a DefinitionTable<'a>,
        regions: &'a Regions,
    ) -> Self {
        Self {
            program,
            definitions,
            regions,
        }
    }

    pub fn of_every_method(&self) -> TraitMethodLifetimes {
        let mut of_traits: FxHashMap<TraitMethodKey, Rc<MethodLifetimes>> = FxHashMap::default();
        let methods = ImplementedMethods::new(self.program);
        (methods.with_their_traits())
            .filter_map(|(method, trait_binding)| {
                let name = self.program.bindings.get(method).name();
                self.may_name_a_lifetime(method, (trait_binding, name))
                    .then(|| {
                        let lifetimes =
                            (of_traits.entry((trait_binding, name))).or_insert_with(|| {
                                Rc::new(self.lifetimes_in_bodies(trait_binding, name))
                            });
                        (method, Rc::clone(lifetimes))
                    })
            })
            .collect()
    }

    fn may_name_a_lifetime(
        &self,
        method: BindingId,
        (trait_binding, name): TraitMethodKey,
    ) -> bool {
        self.lambda(method)
            .is_none_or(|lambda| self.takes_borrowing_function(lambda))
            || !(self.arguments_behind_receiver(trait_binding, name)).is_empty()
    }

    fn lifetimes_in_bodies(&self, trait_binding: BindingId, name: &str) -> MethodLifetimes {
        let behind_receiver = self.arguments_behind_receiver(trait_binding, name);
        let bodies: Vec<&TypedLambda> = self
            .bodies(trait_binding, name)
            .into_iter()
            .filter(|lambda| !behind_receiver.is_empty() || self.takes_borrowing_function(lambda))
            .collect();
        let (called_with_local, flowing) = self.parameter_positions(&bodies);
        let receiver = self.receiver_of(trait_binding, name);
        if !flowing.is_disjoint(&behind_receiver)
            || bodies
                .iter()
                .any(|lambda| self.flows_past_elision(lambda, &flowing, receiver))
        {
            MethodLifetimes::sharing(called_with_local, flowing)
        } else {
            MethodLifetimes::eliding(called_with_local, flowing)
        }
    }

    fn parameter_positions(&self, bodies: &[&TypedLambda]) -> (FxHashSet<usize>, FxHashSet<usize>) {
        let mut called_with_local = FxHashSet::default();
        let mut flowing = FxHashSet::default();
        for lambda in bodies {
            let regions = self.regions;
            let higher_ranked = regions.of(ParameterRole::HigherRanked, *lambda);
            called_with_local.extend(Self::positions(lambda, &higher_ranked));
            flowing.extend(Self::positions(
                lambda,
                &regions.of(ParameterRole::FlowsToResult, *lambda),
            ));
        }
        flowing.retain(|position| !called_with_local.contains(position));
        (called_with_local, flowing)
    }

    fn positions(lambda: &TypedLambda, bindings: &FxHashSet<BindingId>) -> Vec<usize> {
        lambda
            .params
            .iter()
            .enumerate()
            .filter(|(_, param)| bindings.contains(&param.binding))
            .map(|(position, _)| position)
            .collect()
    }

    fn flows_past_elision(
        &self,
        lambda: &TypedLambda,
        flowing: &FxHashSet<usize>,
        receiver: Option<ReceiverKind>,
    ) -> bool {
        let borrows = SignatureBorrows::new(self.program);
        flowing.iter().any(|position| {
            let ty = &lambda.params[*position].ty;
            match receiver {
                Some(_) => borrows.returns_borrow_from_no_argument(ty),
                None => borrows.hides_borrow_from_elision(ty),
            }
        })
    }

    fn bodies(&self, trait_binding: BindingId, name: &str) -> Vec<&'a TypedLambda> {
        self.program
            .trait_method_bodies(trait_binding, name)
            .into_iter()
            .filter_map(|binding| self.lambda(binding))
            .collect()
    }

    fn arguments_behind_receiver(&self, trait_binding: BindingId, name: &str) -> FxHashSet<usize> {
        let Some(declared) = self.declared(trait_binding, name) else {
            return FxHashSet::default();
        };
        let borrowed_receiver = matches!(
            declared.receiver,
            Some(ReceiverKind::Shared | ReceiverKind::Mutable)
        );
        match self
            .definitions
            .definition(declared.declaration())
            .map(|definition| &definition.scheme.body)
        {
            Some(Type::Function(_, parameters, _)) if borrowed_receiver => {
                Self::borrowed_arguments(self.program, parameters)
            }
            _ => FxHashSet::default(),
        }
    }

    fn borrowed_arguments(program: &TypedProgram, parameters: &[Type]) -> FxHashSet<usize> {
        parameters
            .iter()
            .enumerate()
            .skip(1)
            .filter(|(_, parameter)| program.type_holds_borrow(parameter))
            .map(|(position, _)| position)
            .collect()
    }

    fn receiver_of(&self, trait_binding: BindingId, name: &str) -> Option<ReceiverKind> {
        self.declared(trait_binding, name)
            .and_then(|declared| declared.receiver)
    }

    fn declared(&self, trait_binding: BindingId, name: &str) -> Option<&'a TypedTraitMethod> {
        self.program.declared_trait_method(trait_binding, name)
    }

    fn lambda(&self, binding: BindingId) -> Option<&'a TypedLambda> {
        match &self.definitions.definition(binding)?.value.kind {
            TypedExprKind::Fn(lambda) => Some(lambda),
            _ => None,
        }
    }

    fn takes_borrowing_function(&self, lambda: &TypedLambda) -> bool {
        lambda
            .params
            .iter()
            .any(|param| self.program.is_function_returning_borrow(&param.ty))
    }
}
