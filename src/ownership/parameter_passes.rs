use rustc_hash::FxHashMap;

use super::carried_closures::CarriedClosures;
use super::pass_graph::PassGraph;
use crate::core::BindingId;

#[derive(Default)]
pub struct ParameterPasses {
    pub(super) carried: CarriedClosures,
    pub(super) graph: PassGraph,
    pub(super) alias_origins: FxHashMap<BindingId, BindingId>,
}
