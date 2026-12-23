use super::obligations::Implementor;
use super::traits::TraitTable;
use super::ty::{GenericId, Type};
use crate::core::BindingId;

pub struct PossibleInstances<'a, Known> {
    traits: &'a TraitTable,
    path_traits: &'a [BindingId],
    known: Known,
}

impl<'a, Known: Fn(&Type) -> Option<bool>> PossibleInstances<'a, Known> {
    pub fn new(traits: &'a TraitTable, path_traits: &'a [BindingId], known: Known) -> Self {
        Self {
            traits,
            path_traits,
            known,
        }
    }

    pub fn any_satisfies(&self, value: &Type) -> bool {
        self.any_normalized_satisfies(&self.traits.projections().normalize_deep(value))
    }

    fn any_normalized_satisfies(&self, value: &Type) -> bool {
        (self.known)(value).unwrap_or_else(|| self.is_open(value) || self.any_meets_a_row(value))
    }

    fn is_open(&self, value: &Type) -> bool {
        match value {
            Type::Generic(_) => true,
            Type::Named(named, _) => self.traits.projections().is_projection(*named),
            _ => false,
        }
    }

    fn any_meets_a_row(&self, value: &Type) -> bool {
        self.path_traits.iter().any(|path_trait| {
            (self.traits.rows(*path_trait).candidate_rows(value))
                .any(|row| self.any_meets(row, &row.scheme.body, value))
        })
    }

    fn any_meets(&self, row: &Implementor, pattern: &Type, value: &Type) -> bool {
        match pattern {
            Type::Generic(parameter) => {
                !self.requires_the_trait(row, *parameter) || self.any_normalized_satisfies(value)
            }
            _ => self.is_open(value) || self.any_meets_each_part(row, pattern, value),
        }
    }

    fn any_meets_each_part(&self, row: &Implementor, pattern: &Type, value: &Type) -> bool {
        pattern.shares_head_with(value)
            && (pattern.parts().into_iter().zip(value.parts()))
                .all(|(pattern, part)| self.any_meets(row, pattern, part))
    }

    fn requires_the_trait(&self, row: &Implementor, parameter: GenericId) -> bool {
        (row.scheme.params.iter())
            .filter(|param| param.id == parameter)
            .flat_map(|param| &param.bounds)
            .any(|bound| {
                (self.traits).brings(bound, &|brought| {
                    self.path_traits.contains(&brought.binding)
                })
            })
    }
}
