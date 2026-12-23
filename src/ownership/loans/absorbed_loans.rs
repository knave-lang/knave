use super::declared_parts::DeclaredParts;
use super::lent_lifetimes::LentLifetimes;
use super::loan_shape::{DeclaredShape, LoanShape, ReferenceLoan};
use super::outliving_lifetimes::{Outliving, OutlivingLifetimes};
use crate::types::{GenericId, Lifetime, Type};

pub struct AbsorbedLoans<'p> {
    parts: DeclaredParts<'p>,
    elided: Lifetime,
    lifetimes: Vec<Lifetime>,
    generics: Vec<(GenericId, LoanShape)>,
}

impl<'p> AbsorbedLoans<'p> {
    pub fn eliding(elided: Lifetime, parts: DeclaredParts<'p>) -> Self {
        Self {
            parts,
            elided,
            lifetimes: Vec::new(),
            generics: Vec::new(),
        }
    }

    pub fn of(mut self, ty: &Type, shape: &LoanShape) -> Option<Self> {
        self.absorb(ty, shape)?;
        Some(self)
    }

    pub fn lifetimes_kept_by(&self, outliving: &OutlivingLifetimes<'_>) -> Vec<Lifetime> {
        let written = self
            .lifetimes
            .iter()
            .map(|lifetime| Outliving::Lifetime(*lifetime));
        let generics = self
            .generics
            .iter()
            .map(|(generic, _)| Outliving::Generic(*generic));
        let mut kept = self.lifetimes.clone();
        for shorter in written
            .chain(generics)
            .flat_map(|longest| outliving.outlived_by(longest))
        {
            if !kept.contains(&shorter) {
                kept.push(shorter);
            }
        }
        kept
    }

    pub fn generics(&self) -> &[(GenericId, LoanShape)] {
        &self.generics
    }

    fn absorb(&mut self, ty: &Type, shape: &LoanShape) -> Option<()> {
        match (ty, shape) {
            (_, LoanShape::Free) => Some(()),
            (Type::Generic(generic), _) => {
                self.generics.push((*generic, shape.clone()));
                Some(())
            }
            (
                Type::Ref(lifetime, inner) | Type::Mut(lifetime, inner),
                LoanShape::Reference(loan, referent),
            ) => {
                if *loan == ReferenceLoan::Lent {
                    self.lend(*lifetime);
                }
                self.absorb(inner, referent)
            }
            (Type::Named(named, arguments), LoanShape::Declared(declared))
                if *named == declared.owner =>
            {
                self.absorb_declared(arguments, declared)
            }
            _ => self.absorb_container(ty, shape),
        }
    }

    fn absorb_container(&mut self, ty: &Type, shape: &LoanShape) -> Option<()> {
        match (ty, shape) {
            (Type::Named(named, arguments), _) if self.parts.type_parameters(*named).is_none() => {
                self.absorb_contents(arguments, shape)
            }
            (_, LoanShape::Contained(parts)) => self.absorb_each(ty, parts),
            (_, LoanShape::Declared(declared)) if declared.lent == LentLifetimes::None => {
                self.absorb_each(ty, &declared.arguments)
            }
            _ => None,
        }
    }

    fn lend(&mut self, lifetime: Lifetime) {
        let named = lifetime.or_elided(self.elided);
        if !self.lifetimes.contains(&named) {
            self.lifetimes.push(named);
        }
    }

    fn absorb_declared(&mut self, arguments: &[Type], shape: &DeclaredShape) -> Option<()> {
        if shape.lent != LentLifetimes::None {
            self.lend(Lifetime::Elided);
        }
        self.absorb_pairwise(arguments, &shape.arguments)
    }

    fn absorb_contents(&mut self, arguments: &[Type], shape: &LoanShape) -> Option<()> {
        match shape {
            LoanShape::Contained(parts) if parts.len() == arguments.len() => {
                self.absorb_pairwise(arguments, parts)
            }
            _ => arguments
                .iter()
                .filter_map(|argument| self.absorb(argument, shape))
                .last(),
        }
    }

    fn absorb_pairwise(&mut self, types: &[Type], shapes: &[LoanShape]) -> Option<()> {
        types
            .iter()
            .zip(shapes)
            .try_for_each(|(ty, shape)| self.absorb(ty, shape))
    }

    fn absorb_each(&mut self, ty: &Type, shapes: &[LoanShape]) -> Option<()> {
        shapes.iter().try_for_each(|shape| self.absorb(ty, shape))
    }
}
