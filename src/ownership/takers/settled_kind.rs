use crate::types::ClosureKind;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::ownership) struct SettledKind {
    kind: ClosureKind,
    is_kept: bool,
}

impl SettledKind {
    pub(in crate::ownership) fn of(kind: ClosureKind) -> Self {
        Self {
            kind,
            is_kept: false,
        }
    }

    pub(in crate::ownership) fn of_kept(kind: ClosureKind) -> Self {
        Self {
            kind,
            is_kept: true,
        }
    }

    pub(in crate::ownership) fn stronger(self, other: Self) -> Self {
        Self {
            kind: self.kind.max(other.kind),
            is_kept: self.is_kept || other.is_kept,
        }
    }

    pub(in crate::ownership) fn kind(self) -> ClosureKind {
        self.kind
    }

    pub(in crate::ownership) fn is_kept(self) -> bool {
        self.is_kept
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_stronger_of_two_settled_kinds_is_kept_if_either_is() {
        let kept = SettledKind::of_kept(ClosureKind::Fn);
        let stronger = SettledKind::of(ClosureKind::FnMut);
        let expected = SettledKind::of_kept(ClosureKind::FnMut);
        assert_eq!(kept.stronger(stronger), expected);
        assert_eq!(stronger.stronger(kept), expected);
    }
}
