use super::borrow_path::BorrowPath;
use crate::types::{
    GenericId, MentionedGenerics, PassedCall, SchemeBindings, Type, TypedDefinition, TypedExpr,
};

pub struct GenericFlow<'p> {
    definition: &'p TypedDefinition,
    parameters: &'p [Type],
    result: &'p Type,
    path: BorrowPath<'p>,
}

impl<'p> GenericFlow<'p> {
    pub fn through(definition: &'p TypedDefinition, path: BorrowPath<'p>) -> Option<Self> {
        match &definition.scheme.body {
            Type::Function(_, parameters, result) => Some(Self {
                definition,
                parameters,
                result,
                path,
            }),
            _ => None,
        }
    }

    pub fn given_back_whole(&self, call: PassedCall<'p>) -> Vec<&'p TypedExpr> {
        (self.parameters.iter().zip(call.arguments))
            .filter(|(parameter, _)| *parameter == self.result)
            .map(|(_, argument)| &argument.value)
            .collect()
    }

    pub fn gives_back_a_borrow_at(&self, position: usize, callee: &Type) -> bool {
        self.sole_generic_at(position)
            .is_some_and(|generic| self.takes_a_borrow_out(generic, callee))
    }

    pub fn gives_back_what_is_returned_by(&self, callback: usize, callee: &Type) -> bool {
        matches!(self.parameters.get(callback), Some(Type::Function(_, _, returned))
            if Self::sole_generic_of(returned)
                .is_some_and(|generic| self.takes_a_borrow_out(generic, callee)))
    }

    fn takes_a_borrow_out(&self, generic: GenericId, callee: &Type) -> bool {
        MentionedGenerics::of(self.result).ids().contains(&generic)
            && self.stands_for_a_borrower(generic, callee)
    }

    fn stands_for_a_borrower(&self, generic: GenericId, callee: &Type) -> bool {
        SchemeBindings::new(&self.definition.scheme)
            .of_parameter(callee, generic)
            .is_some_and(|bound| self.path.may_hold_a_borrow(&bound))
    }

    pub fn returns_a_known_type_from(&self, callback: usize) -> bool {
        matches!(self.parameters.get(callback), Some(Type::Function(_, _, returned))
            if !MentionedGenerics::of(returned).exist())
    }

    pub fn positions_read_by(&self, callback: usize, callee: &Type) -> Vec<Vec<usize>> {
        match self.parameters.get(callback) {
            Some(Type::Function(_, inputs, _)) => (inputs.iter())
                .map(|input| self.sources_of(input, callee))
                .collect(),
            _ => Vec::new(),
        }
    }

    fn sources_of(&self, input: &Type, callee: &Type) -> Vec<usize> {
        let Some(read) = Self::sole_generic_of(input) else {
            return Vec::new();
        };
        if !self.path.may_hold_a_borrow(input) && !self.stands_for_a_borrower(read, callee) {
            return Vec::new();
        }
        (0..self.parameters.len())
            .filter(|position| self.sole_generic_at(*position) == Some(read))
            .collect()
    }

    fn sole_generic_at(&self, position: usize) -> Option<GenericId> {
        self.parameters
            .get(position)
            .and_then(Self::sole_generic_of)
    }

    fn sole_generic_of(ty: &Type) -> Option<GenericId> {
        match MentionedGenerics::of(ty).ids() {
            [only] => Some(*only),
            _ => None,
        }
    }
}
