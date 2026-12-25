use std::borrow::Cow;

use super::signature_link::SignatureLink;
use crate::types::{Scheme, Type, TypedProgram};

pub struct SignatureShape<'p> {
    pub program: &'p TypedProgram,
    pub parameters: Cow<'p, [Type]>,
    pub result: Cow<'p, Type>,
    pub links: Vec<SignatureLink>,
}

impl<'p> SignatureShape<'p> {
    pub fn of(program: &'p TypedProgram, scheme: &'p Scheme) -> Option<Self> {
        let Type::Function(_, parameters, result) = &scheme.body else {
            return None;
        };
        Some(Self {
            program,
            parameters: Cow::Borrowed(parameters),
            result: Cow::Borrowed(result),
            links: SignatureLink::all_in(&scheme.params, parameters),
        })
    }
}
