use super::called_signature::CalledSignature;
use super::carried_reach::CarriedReach;
use super::carried_sources::{CarriedSources, FunctionCaptures};
use super::carried_type::CarriedType;
use super::declared_sources::DeclaredSources;
use super::hidden_lifetimes::HiddenLifetimes;
use super::passed_functions::{FunctionFlow, PassedFunctions};
use super::signature_link::{PassedFunction, SignatureLink};
use crate::types::{Lifetime, Type, TypedProgram};

pub struct FollowedArgument<'s, 'p> {
    signature: &'s CalledSignature<'p>,
    position: usize,
    sources: CarriedSources,
}

impl<'s, 'p> FollowedArgument<'s, 'p> {
    pub fn new(
        signature: &'s CalledSignature<'p>,
        (position, carried): (usize, &CarriedType),
        functions: &dyn PassedFunctions,
    ) -> Self {
        let search = SourceSearch {
            program: signature.shape().program,
            links: &signature.shape().links,
            functions,
            position,
        };
        Self {
            signature,
            position,
            sources: search.sources(&signature.shape().parameters[position], carried),
        }
    }

    pub fn result(&self) -> CarriedType {
        self.signature.result_from(self.position, &self.sources)
    }

    #[cfg(test)]
    pub fn whole(signature: &'s CalledSignature<'p>, position: usize) -> Self {
        Self::new(
            signature,
            (position, &CarriedType::Whole),
            &super::passed_functions::UnknownFunctions,
        )
    }

    #[cfg(test)]
    pub fn is_untied(&self) -> bool {
        self.result().is_free()
            && (0..self.signature.shape().parameters.len())
                .filter(|other| *other != self.position)
                .all(|other| !self.may_be_stored_in(other))
    }

    pub fn may_be_stored_in(&self, other: usize) -> bool {
        self.signature.stores(self.position, &self.sources, other)
    }

    pub fn inputs_of(&self, other: usize) -> Option<Vec<CarriedType>> {
        let function = (self.signature.shape().links.iter()).find_map(|link| match link {
            SignatureLink::PassedFunction(function) if function.position == other => Some(function),
            _ => None,
        })?;
        Some(function.inputs(self.signature.shape().program, &self.sources))
    }
}

struct SourceSearch<'s, 'p> {
    program: &'p TypedProgram,
    links: &'s [SignatureLink],
    functions: &'s dyn PassedFunctions,
    position: usize,
}

impl SourceSearch<'_, '_> {
    fn sources(&self, declared: &Type, carried: &CarriedType) -> CarriedSources {
        let mut sources = DeclaredSources::of(self.program, declared, carried);
        if !sources.is_empty() && self.passes_a_known_function() {
            sources = CarriedSources {
                captures: FunctionCaptures::TheBorrow,
                ..CarriedSources::default()
            };
        }
        self.settle(&mut sources);
        sources
    }

    fn passes_a_known_function(&self) -> bool {
        self.links.iter().any(|link| match link {
            SignatureLink::PassedFunction(function) if self.is_followed(function) => {
                let inputs = vec![CarriedType::Free; function.parameters.len()];
                self.functions.flow_of(self.position, &inputs).is_some()
            }
            _ => false,
        })
    }

    fn is_followed(&self, function: &PassedFunction) -> bool {
        function.position == self.position
    }

    fn settle(&self, sources: &mut CarriedSources) {
        if sources.is_empty() || self.links.is_empty() {
            return;
        }
        loop {
            let before = sources.clone();
            for link in self.links {
                self.follow(link, sources);
            }
            if *sources == before {
                return;
            }
        }
    }

    fn follow(&self, link: &SignatureLink, sources: &mut CarriedSources) {
        match link {
            SignatureLink::Bound(generic, argument) => Self::join(&[generic, argument], sources),
            SignatureLink::HeldFunction(declared) => self.join_function(declared, sources),
            SignatureLink::PassedFunction(function) => self.follow_passed(function, sources),
        }
    }

    fn join(linked: &[&Type], sources: &mut CarriedSources) {
        if linked.iter().any(|ty| sources.are_mentioned_by(ty)) {
            linked.iter().for_each(|ty| sources.add_mentioned(ty));
        }
    }

    fn join_function(&self, declared: &Type, sources: &mut CarriedSources) {
        if sources.are_mentioned_by(declared) {
            sources.add_mentioned(declared);
            if self.returns_an_unnamed_lifetime(declared) {
                sources.lifetimes.insert(Lifetime::Elided);
            }
        }
    }

    fn returns_an_unnamed_lifetime(&self, declared: &Type) -> bool {
        match declared {
            Type::Function(_, _, result) => HiddenLifetimes::new(self.program).are_in(result),
            _ => false,
        }
    }

    fn follow_passed(&self, function: &PassedFunction, sources: &mut CarriedSources) {
        if !self.is_followed(function) && !sources.are_mentioned_by(&function.declared) {
            return;
        }
        let inputs = function.inputs(self.program, sources);
        match self.functions.flow_of(function.position, &inputs) {
            Some(flow) => self.add_flow(function, &flow, sources),
            None => self.join_function(&function.declared, sources),
        }
    }

    fn add_flow(
        &self,
        function: &PassedFunction,
        flow: &FunctionFlow,
        sources: &mut CarriedSources,
    ) {
        let of = |declared, carried| DeclaredSources::of(self.program, declared, carried);
        sources.absorb(of(&function.result, &flow.result));
        for (parameter, carried) in function.parameters.iter().zip(&flow.parameters) {
            sources.absorb(of(parameter.innermost_referent(), carried));
        }
    }
}

impl PassedFunction {
    fn inputs(&self, program: &TypedProgram, sources: &CarriedSources) -> Vec<CarriedType> {
        let reach = CarriedReach::of(program, sources.clone());
        (self.parameters.iter())
            .map(|parameter| reach.carried_by(parameter))
            .collect()
    }
}
