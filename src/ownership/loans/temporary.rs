use super::holdings::Holdings;
use super::point_id::PointId;
use super::temporary_scope::TemporaryScope;
use crate::types::Type;

pub struct Temporary {
    pub made: PointId,
    pub ty: Type,
    pub held: Holdings,
    pub scope: TemporaryScope,
}

impl Temporary {
    pub fn holding(held: &Holdings, ty: &Type, made: PointId) -> Option<Self> {
        (!held.is_empty()).then(|| Self {
            made,
            ty: ty.clone(),
            held: held.clone(),
            scope: TemporaryScope::default(),
        })
    }
}
