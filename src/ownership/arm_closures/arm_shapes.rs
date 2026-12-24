use super::arm_conflict::{ArmConflict, ArmFunction};
use super::closure_shape::ClosureShape;
use crate::types::TypedExpr;

#[derive(Default)]
pub struct ArmShapes<'p> {
    arms: Vec<(&'p TypedExpr, ClosureShape<'p>)>,
}

impl<'p> ArmShapes<'p> {
    pub fn add(&mut self, arm: &'p TypedExpr, shape: ClosureShape<'p>) {
        self.arms.push((arm, shape));
    }

    pub fn joined(&self, choice: &'p TypedExpr) -> Result<ClosureShape<'p>, ArmConflict<'p>> {
        let mut joined = ClosureShape::Unknown;
        for (position, (_, shape)) in self.arms.iter().enumerate() {
            if joined.conflict_with(shape).is_some()
                && let Some(functions) = self.conflict_at(position)
            {
                return Err(ArmConflict { choice, functions });
            }
            joined = joined.joined(shape);
        }
        Ok(joined)
    }

    fn conflict_at(&self, position: usize) -> Option<[ArmFunction<'p>; 2]> {
        let (arm, shape) = &self.arms[position];
        self.arms[..position].iter().find_map(|(earlier, other)| {
            let (first, second) = other.conflict_with(shape)?;
            Some([
                ArmFunction::new(earlier, first),
                ArmFunction::new(arm, second),
            ])
        })
    }
}
