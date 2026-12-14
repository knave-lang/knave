use crate::requests::Request;

pub struct NameDefinition<'n>(pub &'n str);

impl Request for NameDefinition<'_> {
    type Answer<'a> = ();
}
