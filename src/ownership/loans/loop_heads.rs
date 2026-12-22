use super::point_id::PointId;
use super::temporary_scope::ScopeStart;
use crate::types::TypedBinder;

#[derive(Default)]
pub struct LoopHeads<'w> {
    heads: Vec<LoopHead<'w>>,
}

#[derive(Clone, Copy)]
pub struct LoopHead<'w> {
    pub point: PointId,
    pub parameters: &'w [TypedBinder],
    pub turn: ScopeStart,
}

impl<'w> LoopHeads<'w> {
    pub fn enter(&mut self, head: LoopHead<'w>) {
        self.heads.push(head);
    }

    pub fn leave(&mut self) {
        self.heads.pop();
    }

    pub fn innermost(&self) -> Option<LoopHead<'w>> {
        self.heads.last().copied()
    }
}

#[cfg(test)]
mod tests {
    use super::{LoopHead, LoopHeads};
    use crate::ownership::loans::point_id::PointId;
    use crate::ownership::loans::temporary_scope::ScopeStart;

    struct HeadFixture;

    impl HeadFixture {
        fn at(point: PointId) -> LoopHead<'static> {
            LoopHead {
                point,
                parameters: &[],
                turn: ScopeStart::default(),
            }
        }
    }

    #[test]
    fn the_innermost_loop_is_the_last_one_entered_and_not_yet_left() {
        let mut loops = LoopHeads::default();
        let innermost = |loops: &LoopHeads<'_>| loops.innermost().map(|head| head.point);
        let (outer, inner) = (PointId::new(1), PointId::new(2));
        loops.enter(HeadFixture::at(outer));
        loops.enter(HeadFixture::at(inner));
        assert_eq!(innermost(&loops), Some(inner));
        loops.leave();
        assert_eq!(innermost(&loops), Some(outer));
        loops.leave();
        assert!(loops.innermost().is_none());
    }
}
