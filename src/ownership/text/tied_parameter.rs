use crate::types::{GenericId, Type};

#[derive(Clone, Copy)]
pub struct TiedParameter<'t> {
    declared: &'t Type,
    generic: GenericId,
}

impl<'t> TiedParameter<'t> {
    pub fn new(declared: &'t Type, generic: GenericId) -> Self {
        Self { declared, generic }
    }

    pub fn is_whole(&self) -> bool {
        match self.declared {
            Type::Ref(_, inner) => **inner == Type::Generic(self.generic),
            whole => *whole == Type::Generic(self.generic),
        }
    }

    pub fn is_owned(&self) -> bool {
        *self.declared == Type::Generic(self.generic)
    }

    pub fn wrapped_position(&self) -> Option<usize> {
        let Type::Named(_, declared_arguments) = self.declared else {
            return None;
        };
        let generic = Type::Generic(self.generic);
        let mut positions = (declared_arguments.iter().enumerate())
            .filter(|(_, declared)| **declared == generic)
            .map(|(position, _)| position);
        let first = positions.next()?;
        positions.next().is_none().then_some(first)
    }
}
