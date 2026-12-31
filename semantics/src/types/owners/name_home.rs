#[derive(Clone, Copy, PartialEq, Eq)]
pub struct NameHome {
    pub blocks_out: usize,
    pub scopes_out: usize,
    pub place: HomePlace,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum HomePlace {
    Statement,
    Block,
}
