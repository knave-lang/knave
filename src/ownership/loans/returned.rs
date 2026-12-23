use super::returned_from::ReturnedFrom;

pub enum Returned<'w> {
    Whole,
    CopiedItems,
    Declared(ReturnedFrom<'w>),
}
