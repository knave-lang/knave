use rustc_hash::FxHashSet;

use crate::types::{Lifetime, Type};

pub struct DroppedPart {
    pub ty: Type,
    declared: Option<Type>,
}

impl DroppedPart {
    pub fn declared_as(declared: &Type, ty: Type) -> Self {
        Self {
            ty,
            declared: Some(declared.clone()),
        }
    }

    pub fn argument(ty: &Type) -> Self {
        Self {
            ty: ty.clone(),
            declared: None,
        }
    }

    pub fn declared(&self) -> Option<&Type> {
        self.declared.as_ref()
    }

    pub fn borrowed_lifetimes(&self) -> FxHashSet<Lifetime> {
        let mut lifetimes = FxHashSet::default();
        if let Some(declared) = &self.declared {
            Self::collect_lifetimes(declared, &mut lifetimes);
        }
        if lifetimes.is_empty() {
            lifetimes.insert(Lifetime::Elided);
        }
        lifetimes
    }

    fn collect_lifetimes(ty: &Type, lifetimes: &mut FxHashSet<Lifetime>) {
        lifetimes.extend(ty.reference_lifetime());
        for part in ty.parts() {
            Self::collect_lifetimes(part, lifetimes);
        }
    }
}
