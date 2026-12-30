#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum TextOrigin {
    Embedded,
    Written,
    OwnerBlock,
}
