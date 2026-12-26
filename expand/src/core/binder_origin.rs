#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum BinderOrigin {
    #[default]
    Written,
    Introduced,
    NamedByCompiler,
}

impl BinderOrigin {
    pub fn is_introduced(self) -> bool {
        self == Self::Introduced
    }
}
