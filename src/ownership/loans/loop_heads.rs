use super::open_locals::OpenLocals;
use super::point_id::PointId;
use crate::types::TypedBinder;

#[derive(Default)]
pub struct LoopHeads<'w> {
    heads: Vec<LoopHead<'w>>,
}

struct LoopHead<'w> {
    head: PointId,
    parameters: &'w [TypedBinder],
    open_locals: OpenLocals,
}

impl<'w> LoopHeads<'w> {
    pub fn enter(&mut self, head: PointId, parameters: &'w [TypedBinder]) {
        self.heads.push(LoopHead {
            head,
            parameters,
            open_locals: OpenLocals::default(),
        });
    }

    pub fn leave(&mut self) {
        self.heads.pop();
    }

    pub fn open_locals(&mut self) -> Option<&mut OpenLocals> {
        (self.heads.last_mut()).map(|innermost| &mut innermost.open_locals)
    }

    pub fn innermost_head(&self) -> Option<PointId> {
        self.heads.last().map(|innermost| innermost.head)
    }

    pub fn innermost_parameters(&self) -> Option<&'w [TypedBinder]> {
        self.heads.last().map(|innermost| innermost.parameters)
    }
}

#[cfg(test)]
mod tests {
    use super::LoopHeads;
    use crate::core::BindingId;
    use crate::ownership::loans::point_id::PointId;

    #[test]
    fn the_innermost_loop_is_the_last_one_entered_and_not_yet_left() {
        let mut loops = LoopHeads::default();
        let outer = PointId::new(1);
        let inner = PointId::new(2);
        loops.enter(outer, &[]);
        loops.enter(inner, &[]);
        assert_eq!(loops.innermost_head(), Some(inner));
        loops.leave();
        assert_eq!(loops.innermost_head(), Some(outer));
        assert_eq!(loops.innermost_parameters().map(<[_]>::len), Some(0));
        loops.leave();
        assert!(loops.innermost_head().is_none());
        assert!(loops.innermost_parameters().is_none());
    }

    #[test]
    fn a_loop_keeps_the_open_locals_of_its_own_body() {
        let [outer, inner] = [0, 1].map(BindingId::from_index);
        let mut loops = LoopHeads::default();
        assert!(loops.open_locals().is_none());
        for (point, local) in [(1, outer), (2, inner)] {
            loops.enter(PointId::new(point), &[]);
            loops.open_locals().expect("an entered loop").open(local);
        }
        loops.leave();
        let left = loops.open_locals().expect("the outer loop");
        assert_eq!(left.bindings(), [outer]);
    }
}
