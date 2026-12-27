use super::declared_parts::DeclaredParts;
use super::declared_shape::DeclaredShape;
use super::lent_lifetimes::LentLifetimes;
use super::loan_shape::LoanShape;
use super::outliving::Outliving;
use super::outliving_lifetimes::OutlivingLifetimes;
use super::reference_loan::ReferenceLoan;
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

    fn absorb_declared(
        &mut self,
        arguments: &[Type],
        shape: &DeclaredShape<LoanShape>,
    ) -> Option<()> {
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

#[cfg(test)]
mod tests {
    use super::AbsorbedLoans;
    use crate::core::BindingId;
    use crate::ownership::loans::declared_parts::DeclaredParts;
    use crate::ownership::loans::loan_shape::LoanShape;
    use crate::ownership::loans::outliving_lifetimes::OutlivingLifetimes;
    use crate::ownership::loans::reference_loan::ReferenceLoan;
    use crate::types::{GenericId, Lifetime, Type, TypedSource};

    #[test]
    fn each_part_of_a_rust_type_absorbs_only_its_own_loans() {
        let program = TypedSource::expand("(defn main () (println 1))").typed();
        let (first, second) = (GenericId::new(1), GenericId::new(2));
        let undeclared = BindingId::from_index(u32::MAX);
        let ty = Type::Named(
            undeclared,
            vec![Type::Generic(first), Type::Generic(second)],
        );
        let lent = LoanShape::reference(ReferenceLoan::Lent, LoanShape::Free);
        let shape = LoanShape::contained(vec![lent.clone(), LoanShape::Free]);
        let absorbed = AbsorbedLoans::eliding(Lifetime::Elided, DeclaredParts::new(&program))
            .of(&ty, &shape)
            .expect("the shape fits the type");
        assert_eq!(absorbed.generics(), [(first, lent)]);
    }

    #[test]
    fn an_absorbed_loan_keeps_each_shorter_lifetime_around_it() {
        let program = TypedSource::expand("(defn main () (println 1))").typed();
        let around = Lifetime::written(BindingId::from_index(1));
        let within = Lifetime::written(BindingId::from_index(2));
        let generic = Type::Generic(GenericId::new(1));
        let lent = Type::Ref(within, Box::new(Type::bool()));
        let kept = |ty: &Type| {
            let parts = || DeclaredParts::new(&program);
            let parameter = Type::Ref(around, Box::new(ty.clone()));
            let outliving =
                OutlivingLifetimes::eliding(Lifetime::Elided, parts()).within([&parameter]);
            AbsorbedLoans::eliding(Lifetime::Elided, parts())
                .of(
                    ty,
                    &LoanShape::reference(ReferenceLoan::Lent, LoanShape::Free),
                )
                .expect("the shape fits the type")
                .lifetimes_kept_by(&outliving)
        };
        assert_eq!(kept(&lent), [within, around]);
        assert_eq!(kept(&generic), [around]);
    }
}
