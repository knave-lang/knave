use super::closure_comparison::ClosureComparison;
use super::closure_identity::ClosureIdentity;
use super::closure_shape::ClosureShape;
use crate::core::BindingId;

#[derive(Clone, Copy)]
pub struct ShapePair<'s, 'p> {
    shape: &'s ClosureShape<'p>,
    other: &'s ClosureShape<'p>,
}

impl<'s, 'p> ShapePair<'s, 'p> {
    pub fn new(shape: &'s ClosureShape<'p>, other: &'s ClosureShape<'p>) -> Self {
        Self { shape, other }
    }

    pub fn conflict(self) -> Option<(ClosureIdentity<'p>, ClosureIdentity<'p>)> {
        match (self.shape, self.other) {
            (ClosureShape::Function(identity), ClosureShape::Function(other)) => {
                (ClosureComparison::default().finds_conflict(identity, other))
                    .then(|| (identity.clone(), other.clone()))
            }
            _ => (self.held_pairs()?.1.into_iter()).find_map(Self::conflict),
        }
    }

    pub fn joined(self) -> ClosureShape<'p> {
        match (self.shape, self.other) {
            (ClosureShape::Unknown, known) | (known, ClosureShape::Unknown) => known.clone(),
            (ClosureShape::Function(identity), ClosureShape::Function(other)) => {
                ClosureShape::Function(ClosureComparison::default().joined(identity, other))
            }
            _ => self.merged(Self::joined),
        }
    }

    pub fn agreed(self) -> ClosureShape<'p> {
        match (self.shape, self.other) {
            (ClosureShape::Function(identity), ClosureShape::Function(other))
                if !ClosureComparison::default().finds_difference(identity, other) =>
            {
                self.shape.clone()
            }
            _ => self.merged(Self::agreed),
        }
    }

    pub fn filled(self) -> Option<ClosureShape<'p>> {
        if !self.shape.is_known() {
            return self.other.is_known().then(|| self.other.clone());
        }
        let (owner, pairs) = self.held_pairs()?;
        let fills: Vec<_> = pairs.iter().map(|pair| pair.filled()).collect();
        fills.iter().any(Option::is_some).then(|| {
            let parts = (fills.into_iter().zip(&pairs))
                .map(|(filled, pair)| filled.unwrap_or_else(|| pair.shape.clone()));
            ClosureShape::holder(owner, parts.collect())
        })
    }

    fn merged(self, merge: fn(Self) -> ClosureShape<'p>) -> ClosureShape<'p> {
        self.held_pairs()
            .map_or(ClosureShape::Unknown, |(owner, pairs)| {
                ClosureShape::holder(owner, pairs.into_iter().map(merge).collect())
            })
    }

    fn held_pairs(self) -> Option<(BindingId, Vec<Self>)> {
        let ClosureShape::Holder(owner, parts) = self.shape else {
            return None;
        };
        let pairs = parts.iter().zip(self.other.parts_of(*owner));
        Some((
            *owner,
            pairs.map(|(part, other)| Self::new(part, other)).collect(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::ShapePair;
    use crate::core::BindingId;
    use crate::ownership::arm_closures::closure_identity::ClosureIdentity;
    use crate::ownership::arm_closures::closure_shape::ClosureShape;

    struct Shapes;

    impl Shapes {
        fn parameter(index: u32) -> ClosureShape<'static> {
            ClosureShape::Function(ClosureIdentity::Parameter(BindingId::from_index(index)))
        }

        fn holder(parts: Vec<ClosureShape<'static>>) -> ClosureShape<'static> {
            ClosureShape::holder(BindingId::from_index(0), parts)
        }

        fn known_parts(shape: &ClosureShape<'static>) -> Vec<bool> {
            (shape.parts_of(BindingId::from_index(0)).iter())
                .map(ClosureShape::is_known)
                .collect()
        }
    }

    #[test]
    fn two_holders_agree_on_the_parts_that_hold_one_function() {
        let holder = Shapes::holder(vec![Shapes::parameter(1), Shapes::parameter(2)]);
        let other = Shapes::holder(vec![Shapes::parameter(1), Shapes::parameter(3)]);
        let agreed = ShapePair::new(&holder, &other).agreed();
        assert_eq!(Shapes::known_parts(&agreed), [true, false]);
    }

    #[test]
    fn a_plain_function_agrees_with_no_function_pointer() {
        let plain = ClosureShape::Function(ClosureIdentity::PlainFunction);
        let pointer = ClosureShape::Function(ClosureIdentity::FunctionPointer);
        assert!(!ShapePair::new(&plain, &pointer).agreed().is_known());
        assert!(!ShapePair::new(&pointer, &plain).agreed().is_known());
    }

    #[test]
    fn an_unknown_part_agrees_with_no_function() {
        let holder = Shapes::holder(vec![Shapes::parameter(1), ClosureShape::Unknown]);
        let other = Shapes::holder(vec![Shapes::parameter(1), Shapes::parameter(2)]);
        let agreed = ShapePair::new(&holder, &other).agreed();
        assert_eq!(Shapes::known_parts(&agreed), [true, false]);
    }

    #[test]
    fn a_holder_takes_only_the_parts_that_it_misses() {
        let holder = Shapes::holder(vec![Shapes::parameter(1), ClosureShape::Unknown]);
        let other = Shapes::holder(vec![Shapes::parameter(3), Shapes::parameter(2)]);
        let filled = ShapePair::new(&holder, &other).filled();
        assert!(filled.is_some_and(|filled| Shapes::known_parts(&filled) == [true, true]));
        assert!(ShapePair::new(&holder, &holder).filled().is_none());
    }
}
