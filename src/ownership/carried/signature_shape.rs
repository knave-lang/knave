use std::borrow::Cow;

use super::carried_sources::CarriedSources;
use super::carried_type::CarriedType;
use super::signature_author::SignatureAuthor;
use super::signature_link::SignatureLink;
use crate::types::{Scheme, Type, TypedProgram};

pub struct SignatureShape<'p> {
    pub program: &'p TypedProgram,
    pub parameters: Cow<'p, [Type]>,
    pub result: Cow<'p, Type>,
    pub links: Vec<SignatureLink>,
    pub author: SignatureAuthor,
}

impl<'p> SignatureShape<'p> {
    pub fn of(
        program: &'p TypedProgram,
        scheme: &'p Scheme,
        author: SignatureAuthor,
    ) -> Option<Self> {
        let Type::Function(_, parameters, result) = &scheme.body else {
            return None;
        };
        Some(Self {
            program,
            parameters: Cow::Borrowed(parameters),
            result: Cow::Borrowed(result),
            links: SignatureLink::all_in(&scheme.params, parameters),
            author,
        })
    }

    pub fn returns_a_generic(&self) -> bool {
        matches!(*self.result, Type::Generic(_))
    }

    pub fn names_the_result_in(&self, position: usize) -> bool {
        self.parameters[position].contains(&self.result)
    }

    pub fn shares_a_generic_with_the_result(&self, position: usize) -> bool {
        let mut mentioned = CarriedSources::default();
        mentioned.add_mentioned(&self.parameters[position]);
        mentioned.lifetimes.clear();
        mentioned.are_mentioned_by(&self.result)
    }

    pub fn returned_parameters(&self) -> Option<Vec<usize>> {
        let Type::Generic(returned) = *self.result else {
            return None;
        };
        let mut sources = CarriedSources::default();
        sources.add_generic(returned, &CarriedType::Whole);
        (self.parameters.iter().enumerate())
            .filter(|(_, parameter)| sources.are_mentioned_by(parameter))
            .map(|(position, parameter)| (*parameter == *self.result).then_some(position))
            .collect()
    }
}
