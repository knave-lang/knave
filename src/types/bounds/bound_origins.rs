use crate::core::BindingId;
use crate::source::Span;
use crate::types::inferred_read::InferredRead;

#[derive(Clone, Copy, Debug)]
pub enum BoundOrigin {
    BorrowCopied(Span),
    CopiedAgain(Span),
    ImplBody(Span),
    Included(BindingId),
    InferredRead(InferredRead),
}

impl BoundOrigin {
    pub fn including_trait(&self) -> Option<BindingId> {
        match self {
            Self::Included(including) => Some(*including),
            Self::BorrowCopied(_)
            | Self::CopiedAgain(_)
            | Self::ImplBody(_)
            | Self::InferredRead(_) => None,
        }
    }

    pub fn encloses(&self, fault: Span) -> bool {
        match self {
            Self::BorrowCopied(copied) | Self::CopiedAgain(copied) => copied.contains(fault),
            Self::ImplBody(_) | Self::Included(_) | Self::InferredRead(_) => false,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct BoundOrigins(Vec<BoundOrigin>);

impl BoundOrigins {
    pub fn none() -> Self {
        Self::default()
    }

    pub fn of(origin: BoundOrigin) -> Self {
        Self(vec![origin])
    }

    pub fn add(&mut self, origin: BoundOrigin) {
        self.0.push(origin);
    }

    pub fn inherit(&mut self, required: &BoundOrigins) {
        self.0.extend(required.0.iter().copied());
    }

    pub fn is_needed_by_impl_body(&self) -> bool {
        self.0
            .iter()
            .any(|origin| matches!(origin, BoundOrigin::ImplBody(_)))
    }

    pub fn generalize(&mut self) {
        for origin in &mut self.0 {
            if let BoundOrigin::InferredRead(read) = *origin {
                *origin = BoundOrigin::InferredRead(read.generalized());
            }
        }
    }

    pub fn settle(&mut self) {
        for origin in &mut self.0 {
            if let BoundOrigin::InferredRead(read) = *origin {
                *origin = BoundOrigin::InferredRead(InferredRead::settled(read.read()));
            }
        }
    }

    pub fn as_slice(&self) -> &[BoundOrigin] {
        &self.0
    }
}
