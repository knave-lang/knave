use super::lent_place::LentPlace;
use crate::core::BindingId;

pub struct StoredPlace<'l> {
    pub target: BindingId,
    pub place: LentPlace<'l>,
}
