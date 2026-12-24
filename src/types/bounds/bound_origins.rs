use crate::core::BindingId;
use crate::source::Span;
use crate::types::inferred_read::InferredRead;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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
        self.inherit_each(required.0.iter());
    }

    pub fn inherit_reads(&mut self, repeated: &BoundOrigins) {
        let is_read = |origin: &&BoundOrigin| matches!(origin, BoundOrigin::InferredRead(_));
        self.inherit_each(repeated.0.iter().filter(is_read));
    }

    fn inherit_each<'o>(&mut self, origins: impl Iterator<Item = &'o BoundOrigin>) {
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

#[cfg(test)]
mod tests {
    use super::{BoundOrigin, BoundOrigins};
    use crate::source::{SourceId, Span};
    use crate::types::inferred_read::InferredRead;

    #[test]
    fn a_read_inherited_twice_stays_one_origin() {
        let read = InferredRead::open(Span::new(SourceId::new(0), 0..1));
        let required = BoundOrigins::of(BoundOrigin::InferredRead(read));
        let mut origins = BoundOrigins::none();
        origins.inherit(&required);
        origins.inherit(&required);
        assert_eq!(origins.as_slice(), required.as_slice());
    }
}
