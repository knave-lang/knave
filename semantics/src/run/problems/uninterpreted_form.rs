#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UninterpretedForm(&'static str);

impl UninterpretedForm {
    pub const TRAIT_CALL: Self = Self("a call of a trait's method");
    pub const TRAIT_OBJECT: Self = Self("a trait object");
    pub const RUST_TEMPLATE: Self = Self("a `rust` template that the program writes");
    pub const SYNTHETIC_TEMPLATE: Self = Self("this operation on a collection or a text");
    pub const COLLECTION_WRITE: Self = Self("a write to an item of a collection");
    pub const MAP_UPDATE: Self = Self("an update of a map");
    pub const NUMBER_OF_OPEN_TYPE: Self = Self("a number of this type");
    pub const FIELD_OF_FOREIGN_TYPE: Self = Self("a read of a field of this type");
    pub const VALUE_WITH_DESTRUCTOR: Self = Self("a value whose type has a destructor");
    pub(super) const MAIN_PARAMETER: Self = Self("a `main` that takes a parameter");
    pub const MAIN_RESULT: Self = Self("a `main` that returns a `result`");

    pub(super) fn title(self) -> String {
        format!("the interpreter cannot run {}", self.0)
    }
}
