use super::holdings::Holdings;
use super::point_id::PointId;
use crate::types::Type;

pub struct Temporary {
    pub made: PointId,
    pub ty: Type,
    pub held: Holdings,
    outlives_its_let: bool,
    ended: Option<PointId>,
}

impl Temporary {
    pub fn holding(held: &Holdings, ty: &Type, made: PointId) -> Option<Self> {
        let holds_something = *held != Holdings::default();
        holds_something.then(|| Self {
            made,
            ty: ty.clone(),
            held: held.clone(),
            outlives_its_let: false,
            ended: None,
        })
    }

    pub fn outliving_its_let(self) -> Self {
        Self {
            outlives_its_let: true,
            ..self
        }
    }

    pub fn end_with_a_let_at(&mut self, point: PointId) {
        if !self.outlives_its_let {
            self.end_at(point);
        }
    }

    pub fn end_at(&mut self, point: PointId) {
        self.ended.get_or_insert(point);
    }

    pub fn is_alive_at(&self, point: PointId) -> bool {
        self.made < point && self.ended.is_none_or(|ended| point < ended)
    }
}
