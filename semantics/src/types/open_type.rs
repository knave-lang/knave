use super::projection::ProjectionTable;
use super::rebuilt_type::RebuiltType;
use super::ty::{Type, TypeVar};

pub struct OpenType<'a> {
    projections: &'a ProjectionTable,
}

impl<'a> OpenType<'a> {
    pub fn new(projections: &'a ProjectionTable) -> Self {
        Self { projections }
    }

    pub fn of(&self, value: &Type) -> Type {
        self.opened(&self.projections.normalize_deep(value))
    }

    fn opened(&self, value: &Type) -> Type {
        if self.is_chosen_by_a_caller(value) {
            Type::Var(TypeVar::new(0))
        } else {
            RebuiltType::with_each_part(value, |part| self.opened(part))
        }
    }

    fn is_chosen_by_a_caller(&self, value: &Type) -> bool {
        match value {
            Type::Generic(_) => true,
            Type::Named(named, _) => self.projections.is_projection(*named),
            _ => false,
        }
    }
}
