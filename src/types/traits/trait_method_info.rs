use std::rc::Rc;

use crate::core::BindingId;
use crate::types::impls::SelfPlace;
use crate::types::receiver_kind::ReceiverKind;

pub struct TraitMethodInfo {
    pub trait_binding: BindingId,
    pub rust_name: Rc<str>,
    pub receiver: Option<ReceiverKind>,
    pub self_place: Option<SelfPlace>,
}
