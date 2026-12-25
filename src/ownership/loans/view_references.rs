use super::declared_parts::DeclaredParts;
use crate::types::{Lifetime, Type};

pub struct ViewReferences<'p> {
    parts: DeclaredParts<'p>,
    lifetime: Lifetime,
}

impl<'p> ViewReferences<'p> {
    pub fn lent_by(lifetime: Lifetime, parts: DeclaredParts<'p>) -> Self {
        Self { parts, lifetime }
    }

    pub fn are_all_that_hold_it(&self, declared: &Type, returned: &Type) -> bool {
        let lent = self.lent_in(declared, returned);
        !lent.is_empty() && lent.into_iter().all(|reaches_a_view| reaches_a_view)
    }

    fn lent_in(&self, declared: &Type, returned: &Type) -> Vec<bool> {
        match (declared, returned) {
            (
                Type::Ref(lifetime, inner) | Type::Mut(lifetime, inner),
                Type::Ref(_, referent) | Type::Mut(_, referent),
            ) => {
                let reaches_a_view =
                    matches!(**inner, Type::Generic(_)) && referent.is_held_as_view();
                let own = (*lifetime == self.lifetime).then_some(reaches_a_view);
                own.into_iter()
                    .chain(self.lent_in(inner, referent))
                    .collect()
            }
            (Type::Named(named, arguments), Type::Named(_, instances)) => {
                let is_hidden =
                    self.lifetime == Lifetime::Elided && self.parts.hides_a_lifetime(*named);
                let nested = arguments
                    .iter()
                    .zip(instances)
                    .flat_map(|(argument, instance)| self.lent_in(argument, instance));
                is_hidden
                    .then_some(false)
                    .into_iter()
                    .chain(nested)
                    .collect()
            }
            _ => Vec::new(),
        }
    }
}
