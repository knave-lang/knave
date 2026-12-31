use super::PrimitiveType;

pub struct RustPrimitive;

impl RustPrimitive {
    pub fn named(name: &str) -> Option<PrimitiveType> {
        PrimitiveType::writable().find(|primitive| primitive.names().rust() == name)
    }
}
