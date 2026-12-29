use crate::core::BindingId;
use crate::types::ClosureKind;

pub struct FirstCaptures {
    changed: Option<BindingId>,
    moved: Option<BindingId>,
}

impl FirstCaptures {
    pub fn new(changed: Option<BindingId>, moved: Option<BindingId>) -> Self {
        Self { changed, moved }
    }

    pub fn behind(&self, kind: ClosureKind) -> Option<BindingId> {
        match kind {
            ClosureKind::Fn => None,
            ClosureKind::FnMut => self.changed,
            ClosureKind::FnOnce => self.moved,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct CapturesFixture;

    impl CapturesFixture {
        const CHANGED: BindingId = BindingId::from_index(1);
        const MOVED: BindingId = BindingId::from_index(2);

        fn behind(kind: ClosureKind) -> Option<BindingId> {
            FirstCaptures::new(Some(Self::CHANGED), Some(Self::MOVED)).behind(kind)
        }
    }

    #[test]
    fn no_capture_is_behind_fn() {
        assert_eq!(CapturesFixture::behind(ClosureKind::Fn), None);
    }

    #[test]
    fn the_changed_capture_is_behind_fn_mut() {
        let behind = CapturesFixture::behind(ClosureKind::FnMut);
        assert_eq!(behind, Some(CapturesFixture::CHANGED));
    }

    #[test]
    fn the_moved_capture_is_behind_fn_once() {
        let behind = CapturesFixture::behind(ClosureKind::FnOnce);
        assert_eq!(behind, Some(CapturesFixture::MOVED));
    }
}
