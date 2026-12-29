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

    pub fn shares_a_borrower_at(&self, position: usize, callee: &Type) -> bool {
        self.borrowers_in(&self.parameters[position], callee)
            .any(|borrower| self.returns(borrower))
    }

    pub fn gives_back_what_is_returned_by(&self, callback: usize, callee: &Type) -> bool {
        matches!(self.parameters.get(callback), Some(Type::Function(_, _, returned))
            if self.gives_back_every_borrow_of(returned, callee))
    }

    fn gives_back_every_borrow_of(&self, returned: &Type, callee: &Type) -> bool {
        !self.path.may_hold_a_borrow(returned)
            && (self.borrowers_in(returned, callee)).all(|borrower| self.returns(borrower))
    }

    fn borrowers_in(&self, ty: &Type, callee: &Type) -> impl Iterator<Item = GenericId> {
        (MentionedGenerics::of(ty).into_ids().into_iter())
            .filter(|generic| self.stands_for_a_borrower(*generic, callee))
    }

    fn returns(&self, generic: GenericId) -> bool {
        MentionedGenerics::of(self.result).ids().contains(&generic)
    }

    fn takes_a_borrow_out(&self, generic: GenericId, callee: &Type) -> bool {
        self.returns(generic) && self.stands_for_a_borrower(generic, callee)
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
        let is_a_borrower = self.stands_for_a_borrower(read, callee);
        if !self.path.may_hold_a_borrow(input) && !is_a_borrower {
            return Vec::new();
        }
        (0..self.parameters.len())
            .filter(|position| {
                self.sole_generic_at(*position) == Some(read)
                    || is_a_borrower && self.mentions_at(*position, read)
            })
            .collect()
    }

    fn mentions_at(&self, position: usize, generic: GenericId) -> bool {
        MentionedGenerics::of(&self.parameters[position])
            .ids()
            .contains(&generic)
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
