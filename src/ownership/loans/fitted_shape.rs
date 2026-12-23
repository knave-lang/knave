use super::declared_parts::DeclaredParts;
use super::loan_shape::LoanShape;
use crate::types::Type;

pub struct FittedShape<'p> {
    parts: DeclaredParts<'p>,
}

impl<'p> FittedShape<'p> {
    pub fn new(parts: DeclaredParts<'p>) -> Self {
        Self { parts }
    }

    pub fn to(&self, ty: &Type, shape: LoanShape) -> LoanShape {
        self.fitted(ty, &shape).unwrap_or(shape)
    }

    fn fitted(&self, ty: &Type, shape: &LoanShape) -> Option<LoanShape> {
        match (ty, shape) {
            (_, LoanShape::Free) => Some(LoanShape::Free),
            (Type::Ref(_, inner) | Type::Mut(_, inner), LoanShape::Reference(loan, referent)) => {
                Some(LoanShape::reference(*loan, self.fitted(inner, referent)?))
            }
            (Type::Named(named, items), _) if self.parts.type_parameters(*named).is_none() => {
                self.contained(items, shape)
            }
            (Type::Named(named, _), LoanShape::Declared(declared)) => {
                (declared.owner == *named).then(|| shape.clone())
            }
            _ => None,
        }
    }

    fn contained(&self, items: &[Type], shape: &LoanShape) -> Option<LoanShape> {
        let held: Vec<Option<LoanShape>> = match shape {
            LoanShape::Contained(parts) if parts.len() == items.len() => items
                .iter()
                .zip(parts)
                .map(|(item, part)| self.fitted(item, part))
                .collect(),
            _ => items.iter().map(|item| self.fitted(item, shape)).collect(),
        };
        held.iter().any(Option::is_some).then(|| {
            LoanShape::contained(
                held.into_iter()
                    .map(|part| part.unwrap_or(LoanShape::Free))
                    .collect(),
            )
        })
    }
}

#[cfg(test)]
mod tests {
    use super::FittedShape;
    use crate::ownership::lambda_source::LambdaSource;
    use crate::ownership::loans::declared_parts::DeclaredParts;
    use crate::ownership::loans::loan_shape::{LoanShape, ReferenceLoan};
    use crate::types::Type;

    struct ShapeFixture {
        source: LambdaSource,
    }

    impl ShapeFixture {
        fn lent() -> LoanShape {
            LoanShape::reference(ReferenceLoan::Lent, LoanShape::Free)
        }

        fn new() -> Self {
            Self {
                source: LambdaSource::new(
                    "(defn main ()\n  (local v (vec \"a\"))\n  (println (len v)))",
                ),
            }
        }

        fn vector(&self) -> &Type {
            &self.source.binder("v").ty
        }

        fn fitted(&self, ty: &Type, shape: LoanShape) -> LoanShape {
            FittedShape::new(DeclaredParts::new(self.source.program())).to(ty, shape)
        }
    }

    #[test]
    fn a_loan_of_an_item_is_contained_by_the_vector_that_holds_it() {
        let fixture = ShapeFixture::new();
        assert_eq!(
            fixture.fitted(fixture.vector(), ShapeFixture::lent()),
            LoanShape::contained(vec![ShapeFixture::lent()])
        );
    }

    #[test]
    fn a_shape_that_fits_no_part_of_the_type_is_kept() {
        let fixture = ShapeFixture::new();
        assert_eq!(
            fixture.fitted(&Type::unit(), ShapeFixture::lent()),
            ShapeFixture::lent()
        );
    }
}
