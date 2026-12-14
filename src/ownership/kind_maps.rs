use super::kind_map::KindMap;

#[derive(Clone, Copy)]
pub struct KindMaps<'a> {
    pub parameters: &'a KindMap,
    pub bindings: &'a KindMap,
    pub results: &'a KindMap,
}
