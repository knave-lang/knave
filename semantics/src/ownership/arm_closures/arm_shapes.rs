use super::arm_conflict::{ArmConflict, ArmFunction};
use super::closure_shape::ClosureShape;
use super::shape_pair::ShapePair;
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
            if ShapePair::new(&joined, shape).conflict().is_some()
                && let Some(functions) = self.conflict_at(position)
            {
                return Err(ArmConflict::new(choice, functions));
            }
            joined = ShapePair::new(&joined, shape).joined();
        }
        Ok(joined)
    }

    fn conflict_at(&self, position: usize) -> Option<[ArmFunction<'p>; 2]> {
        let (arm, shape) = &self.arms[position];
        self.arms[..position].iter().find_map(|(earlier, other)| {
            let (first, second) = ShapePair::new(other, shape).conflict()?;
            Some([
                ArmFunction::new(earlier, first),
                ArmFunction::new(arm, second),
            ])
        })
    }
}
