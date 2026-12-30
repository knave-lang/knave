use crate::core::BindingId;
use crate::source::Span;
use crate::types::copy::CopyingUse;
use crate::types::inferred_read::InferredRead;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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

    pub fn is_inferred_read(&self) -> bool {
        matches!(self, Self::InferredRead(_))
    }

    pub fn keeps_a_write(&self) -> bool {
        matches!(self, Self::Copied(copying) if copying.keeps_a_write())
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

    pub fn inherit<'o>(&mut self, origins: impl IntoIterator<Item = &'o BoundOrigin>) {
        for origin in origins {
            if !self.0.contains(origin) {
                self.0.push(*origin);
            }
        }
    }

    pub fn needed_in_impl_body(&self) -> Option<Span> {
        self.0.iter().find_map(|origin| match origin {
            BoundOrigin::ImplBody(needed) => Some(*needed),
            _ => None,
        })
    }

    pub fn replace_reads(&mut self, replaced: impl Fn(InferredRead) -> InferredRead) {
        for origin in &mut self.0 {
            if let BoundOrigin::InferredRead(read) = *origin {
                *origin = BoundOrigin::InferredRead(replaced(read));
            }
        }
    }

    pub fn as_slice(&self) -> &[BoundOrigin] {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use super::{BoundOrigin, BoundOrigins};
    use crate::source::{SourceId, Span};
    use crate::types::copy::CopyingUse;
    use crate::types::inferred_read::InferredRead;

    #[test]
    fn a_read_inherited_twice_stays_one_origin() {
        let read = InferredRead::open(Span::new(SourceId::new(0), 0..1));
        let required = BoundOrigins::of(BoundOrigin::InferredRead(read));
        let mut origins = BoundOrigins::none();
        origins.inherit(required.as_slice());
        origins.inherit(required.as_slice());
        assert_eq!(origins.as_slice(), required.as_slice());
    }

    #[test]
    fn a_copy_encloses_a_fault_inside_the_use_that_needs_it() {
        let place = |range| Span::new(SourceId::new(0), range);
        let copied = BoundOrigin::Copied(CopyingUse::BesideWrite(place(2..8)));
        assert!(copied.encloses(place(3..5)));
        assert!(!copied.encloses(place(9..10)));
    }
}
