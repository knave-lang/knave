use super::bound_names::BoundNames;
use super::referenced_borrow::ReferencedBorrow;
use crate::emit::owner_rules::OwnerRules;
use crate::types::TypedExpr;

#[derive(Clone, Copy)]
pub enum EarlyReleases {
    Allowed,
    WithheldFromSomeForms,
    Withheld,
}

impl EarlyReleases {
    pub fn of_the_definition(rules: &OwnerRules<'_>) -> Self {
        let definition = rules.locals().definition();
        let is_possible = rules.plan().bodies().reference_a_borrow();
        if is_possible && ReferencedBorrow::new(rules).is_a_result_anywhere_in(definition) {
            Self::WithheldFromSomeForms
        } else {
            Self::Allowed
        }
    }

    pub fn within(self, value: &TypedExpr, rules: &OwnerRules<'_>) -> Self {
        match self {
            Self::WithheldFromSomeForms
                if ReferencedBorrow::new(rules).is_a_result_within(value) =>
            {
                Self::Withheld
            }
            _ => self,
        }
    }

    pub fn names<'b, 'p>(self, names: BoundNames<'b, 'p>) -> Option<BoundNames<'b, 'p>> {
        match self {
            Self::Withheld => names.without_early_release(),
            Self::Allowed | Self::WithheldFromSomeForms => Some(names),
        }
    }
}
