use crate::core::BindingId;
use crate::source::Span;
use crate::types::copy::copying_use::CopyingUse;
use crate::types::inferred_read::InferredRead;

#[derive(Clone, Copy, Debug)]
pub enum BoundOrigin {
    BorrowCopied(Span),
    Copied(CopyingUse),
    ImplBody(Span),
    Included(BindingId),
    InferredRead(InferredRead),
}

impl BoundOrigin {
    pub fn including_trait(&self) -> Option<BindingId> {
        match self {
            Self::Included(including) => Some(*including),
            Self::BorrowCopied(_) | Self::Copied(_) | Self::ImplBody(_) | Self::InferredRead(_) => {
                None
            }
        }
    }

    pub fn copied_at(&self) -> Option<Span> {
        match self {
            Self::Copied(copying) => Some(copying.span()),
            _ => None,
        }
    }

    pub fn encloses(&self, fault: Span) -> bool {
        match self {
            Self::BorrowCopied(copied) => copied.contains(fault),
            Self::Copied(copying) => copying.span().contains(fault),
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

    pub fn needed_in_impl_body(&self) -> Option<Span> {
        self.0.iter().find_map(|origin| match origin {
            BoundOrigin::ImplBody(needed) => Some(*needed),
            _ => None,
        })
    }

    pub fn generalize(&mut self) {
        for origin in &mut self.0 {
            if let BoundOrigin::InferredRead(read) = *origin {
                *origin = BoundOrigin::InferredRead(read.generalized());
            }
        }
    }

    pub fn as_slice(&self) -> &[BoundOrigin] {
        &self.0
    }
}
