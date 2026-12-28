#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum LentExtent {
    #[default]
    Place,
    Referent,
}
