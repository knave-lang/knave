use crate::ownership::loans::expression_walk::ExpressionWalk;
use crate::ownership::loans::point_id::PointId;
use crate::types::TypedExpr;

#[derive(Clone, Copy)]
pub struct CallPoints {
    received: PointId,
    changed: PointId,
}

impl CallPoints {
    pub fn after<'w>(
        evaluated: PointId,
        callee: &TypedExpr,
        walk: &mut dyn ExpressionWalk<'w>,
    ) -> Self {
        let kept = walk.rules().kept_reads().borrows();
        let received = walk.builder().join(&[evaluated]);
        if kept.operands_are_read_before_the_change_of(callee) {
            Self {
                received,
                changed: walk.builder().join(&[received]),
            }
        } else {
            Self::from(received)
        }
    }

    pub fn received(self) -> PointId {
        self.received
    }

    pub fn changed(self) -> PointId {
        self.changed
    }
}

impl From<PointId> for CallPoints {
    fn from(point: PointId) -> Self {
        Self {
            received: point,
            changed: point,
        }
    }
}
