#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemKind {
    Function,
    Const,
    Static,
    Struct,
    Enum,
}
