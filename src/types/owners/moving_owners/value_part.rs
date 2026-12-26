use crate::core::BindingId;
use crate::types::ty::Type;
use crate::types::typed::{TypedBinder, TypedPattern, TypedPatternKind};

#[derive(Clone, PartialEq)]
pub(super) enum PartStep {
    Held(BindingId, usize),
    Inside(Type),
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

    pub(super) fn held_by(holder: BindingId, position: usize) -> Self {
        Self {
            steps: vec![PartStep::Held(holder, position)],
        }
    }

    pub(super) fn of_any(ty: Type) -> Self {
        Self {
            steps: vec![PartStep::Inside(ty)],
        }
    }

    pub(super) fn of_part(&self, inner: &Self) -> Self {
        Self {
            steps: [self.steps.as_slice(), &inner.steps].concat(),
        }
    }

    pub(super) fn in_value_of(&self, ty: &Type) -> Self {
        match self.split_outermost() {
            Some((PartStep::Inside(sought), inner)) if sought == ty => inner,
            _ => self.clone(),
        }
    }

    pub(super) fn sought_inside(&self) -> Self {
        match self.steps.first() {
            Some(PartStep::Inside(_)) => self.clone(),
            _ => Self::default(),
        }
    }

    pub(super) fn split_outermost(&self) -> Option<(&PartStep, Self)> {
        let (outermost, inner) = self.steps.split_first()?;
        let inner = Self {
            steps: inner.to_vec(),
        };
        Some((outermost, inner))
    }
}
