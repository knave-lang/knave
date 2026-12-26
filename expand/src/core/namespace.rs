#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Namespace {
    Value,
    Type,
}

impl Namespace {
    pub const IMPORTED: [Self; 2] = [Self::Value, Self::Type];
}
