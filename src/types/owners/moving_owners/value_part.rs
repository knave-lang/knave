use crate::core::BindingId;
use crate::types::typed::{TypedBinder, TypedPattern, TypedPatternKind};

#[derive(Clone, Copy)]
pub(super) struct PartStep {
    pub(super) holder: BindingId,
    pub(super) position: usize,
}

#[derive(Clone, Default)]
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
                        let holder = *holder;
                        (self.then([PartStep { holder, position }])).bound_by(part)
                    })
                    .collect()
            }
            TypedPatternKind::Wildcard | TypedPatternKind::Literal(..) => Vec::new(),
        }
    }

    pub(super) fn of_part(&self, inner: &Self) -> Self {
        self.then(inner.steps.iter().copied())
    }

    fn then(&self, steps: impl IntoIterator<Item = PartStep>) -> Self {
        Self {
            steps: self.steps.iter().copied().chain(steps).collect(),
        }
    }

    pub(super) fn split_outermost(&self) -> Option<(PartStep, Self)> {
        let (outermost, inner) = self.steps.split_first()?;
        let inner = Self {
            steps: inner.to_vec(),
        };
        Some((*outermost, inner))
    }
}
