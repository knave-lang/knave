use super::ty::{GenericId, Type};

#[derive(Default)]
pub(super) struct HeldUnknowns {
    held: Vec<Type>,
}

impl HeldUnknowns {
    pub(super) fn add_open(&mut self, held: Type) {
        if !held.is_concrete() && !self.held.contains(&held) {
            self.held.push(held);
        }
    }

    pub(super) fn add_held_by_value(&mut self, held_type: &Type) {
        match held_type {
            Type::Var(_) | Type::Generic(_) => self.add_open(held_type.clone()),
            Type::Ref(_, referent) | Type::Mut(_, referent)
                if matches!(**referent, Type::Var(_) | Type::Generic(_)) => {}
            other => (other.parts().into_iter()).for_each(|part| self.add_held_by_value(part)),
        }
    }

    pub(super) fn add_held_behind_reference(&mut self, held_type: &Type) {
        if !matches!(held_type, Type::Var(_) | Type::Generic(_)) {
            self.add_held_by_value(held_type);
        }
    }

    pub(super) fn generics(&self) -> impl Iterator<Item = GenericId> + '_ {
        self.held.iter().filter_map(|held| match held {
            Type::Generic(generic) => Some(*generic),
            _ => None,
        })
    }

    pub(super) fn is_empty(&self) -> bool {
        self.held.is_empty()
    }

    pub(super) fn into_types(self) -> Vec<Type> {
        self.held
    }
}
