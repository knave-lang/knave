use super::declared_parts::DeclaredParts;
use crate::types::{GenericId, Lifetime, Type};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outliving {
    Lifetime(Lifetime),
    Generic(GenericId),
}

pub struct OutlivingLifetimes<'p> {
    parts: DeclaredParts<'p>,
    elided: Lifetime,
    outlived: Vec<(Outliving, Lifetime)>,
}

impl<'p> OutlivingLifetimes<'p> {
    pub fn eliding(elided: Lifetime, parts: DeclaredParts<'p>) -> Self {
        Self {
            parts,
            elided,
            outlived: Vec::new(),
        }
    }

    pub fn within<'t>(mut self, types: impl IntoIterator<Item = &'t Type>) -> Self {
        for ty in types {
            self.note(ty, None);
        }
        self
    }

    pub fn outlived_by(&self, longest: Outliving) -> Vec<Lifetime> {
        let mut outlived: Vec<Lifetime> = Vec::new();
        let mut pending = vec![longest];
        while let Some(longer) = pending.pop() {
            for shorter in self.directly_outlived_by(longer) {
                if !outlived.contains(&shorter) {
                    outlived.push(shorter);
                    pending.push(Outliving::Lifetime(shorter));
                }
            }
        }
        outlived
    }

    fn directly_outlived_by(&self, longer: Outliving) -> impl Iterator<Item = Lifetime> + '_ {
        self.outlived
            .iter()
            .filter(move |(outliving, _)| *outliving == longer)
            .map(|(_, shorter)| *shorter)
    }

    fn note(&mut self, ty: &Type, around: Option<Lifetime>) {
        match ty {
            Type::Ref(lifetime, inner) | Type::Mut(lifetime, inner) => {
                let named = lifetime.or_elided(self.elided);
                self.outlive(Outliving::Lifetime(named), around);
                self.note(inner, Some(named));
            }
            Type::Named(named, arguments) => {
                if self.parts.hides_a_lifetime(*named) {
                    self.outlive(Outliving::Lifetime(self.elided), around);
                }
                for argument in arguments {
                    self.note(argument, around);
                }
            }
            Type::Generic(generic) => self.outlive(Outliving::Generic(*generic), around),
            _ => {}
        }
    }

    fn outlive(&mut self, longer: Outliving, around: Option<Lifetime>) {
        self.outlived
            .extend(around.map(|shorter| (longer, shorter)));
    }
}

#[cfg(test)]
mod tests {
    use super::{Outliving, OutlivingLifetimes};
    use crate::core::BindingId;
    use crate::ownership::lambda_source::LambdaSource;
    use crate::ownership::loans::declared_parts::DeclaredParts;
    use crate::types::{Lifetime, Type, TypedSource};

    struct LifetimeFixture;

    impl LifetimeFixture {
        fn lifetime(index: u32) -> Lifetime {
            Lifetime::written(BindingId::from_index(index))
        }

        fn nested(outer: u32, inner: u32) -> Type {
            let referent = Type::Ref(Self::lifetime(inner), Box::new(Type::bool()));
            Type::Ref(Self::lifetime(outer), Box::new(referent))
        }

        fn outlived_by(longest: u32, types: &[Type]) -> Vec<Lifetime> {
            let program = TypedSource::expand("(defn main () (println 1))").typed();
            OutlivingLifetimes::eliding(Lifetime::Elided, DeclaredParts::new(&program))
                .within(types)
                .outlived_by(Outliving::Lifetime(Self::lifetime(longest)))
        }
    }

    #[test]
    fn an_inner_lifetime_outlives_every_lifetime_around_it() {
        let types = [LifetimeFixture::nested(1, 2), LifetimeFixture::nested(2, 3)];
        assert_eq!(
            LifetimeFixture::outlived_by(3, &types),
            [LifetimeFixture::lifetime(2), LifetimeFixture::lifetime(1)]
        );
    }

    #[test]
    fn an_outer_lifetime_outlives_no_lifetime_beneath_it() {
        let types = [LifetimeFixture::nested(1, 2)];
        assert_eq!(LifetimeFixture::outlived_by(1, &types), []);
    }

    #[test]
    fn a_lifetime_that_a_struct_hides_outlives_the_lifetime_around_it() {
        let source = LambdaSource::new(
            "(defstruct tag :label (ref str)) (defn main () (local tag (->tag :label \"a\")) (println 1))",
        );
        let around = LifetimeFixture::lifetime(1);
        let lent = Type::Ref(around, Box::new(source.bound("tag").ty.clone()));
        let parts = DeclaredParts::new(source.program());
        let outliving = OutlivingLifetimes::eliding(Lifetime::Elided, parts).within([&lent]);
        let hidden = Outliving::Lifetime(Lifetime::Elided);
        assert_eq!(outliving.outlived_by(hidden), [around]);
    }
}
