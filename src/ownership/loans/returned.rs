use super::returned_from::ReturnedFrom;

pub enum Returned<'w> {
    Whole,
    Possible,
    Declared(ReturnedFrom<'w>),
}
