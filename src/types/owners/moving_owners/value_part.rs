use crate::core::BindingId;
use crate::types::ty::Type;
use crate::types::typed::{TypedBinder, TypedPattern, TypedPatternKind};

#[derive(Clone, PartialEq)]
pub(super) enum PartStep {
    Held(BindingId, usize),
    OfTypeArgument(usize),
}

#[derive(Clone, Default, PartialEq)]
pub(super) struct ValuePart {
    steps: Vec<PartStep>,
}

impl ValuePart {
    pub(super) fn each_bound_by(pattern: &TypedPattern) -> Vec<(&TypedBinder, Self)> {
        Self::default().bound_by(pattern)
    }

    fn bound_by<'p>(&self, pattern: &'p TypedPattern) -> Vec<(&'p TypedBinder, Self)> {
        match &pattern.kind {
            TypedPatternKind::Bind(binder) => vec![(binder, self.clone())],
            TypedPatternKind::Variant(holder, parts) | TypedPatternKind::Struct(holder, parts) => {
                (parts.iter().enumerate())
                    .flat_map(|(position, part)| {
                        self.of_part(&Self::held_by(*holder, position))
                            .bound_by(part)
                    })
                    .collect()
            }
            TypedPatternKind::Wildcard | TypedPatternKind::Literal(..) => Vec::new(),
        }
    }

    pub(super) fn each_declared_as(sought: &Type, within: &Type) -> Vec<Self> {
        match within.referent().innermost_referent() {
            found if found == sought => vec![Self::default()],
            Type::Named(_, arguments) => (arguments.iter().enumerate())
                .flat_map(|(position, argument)| {
                    (Self::each_declared_as(sought, argument).into_iter())
                        .map(move |inner| Self::of_type_argument(position).of_part(&inner))
                })
                .collect(),
            _ => Vec::new(),
        }
    }

    pub(super) fn held_by(holder: BindingId, position: usize) -> Self {
        Self {
            steps: vec![PartStep::Held(holder, position)],
        }
    }

    pub(super) fn of_type_argument(position: usize) -> Self {
        Self {
            steps: vec![PartStep::OfTypeArgument(position)],
        }
    }

    pub(super) fn of_part(&self, inner: &Self) -> Self {
        Self {
            steps: [self.steps.as_slice(), &inner.steps].concat(),
        }
    }

    pub(super) fn split_outermost(&self) -> Option<(&PartStep, Self)> {
        let (outermost, _) = self.steps.split_first()?;
        Some((outermost, self.below(1)))
    }

    pub(super) fn below(&self, depth: usize) -> Self {
        Self {
            steps: self.steps.iter().skip(depth).cloned().collect(),
        }
    }
}
