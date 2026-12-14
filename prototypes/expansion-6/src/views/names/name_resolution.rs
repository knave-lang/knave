use super::NameResolver;
use crate::requests::Request;

pub struct NameResolution;

impl Request for NameResolution {
    type Answer<'a> = NameResolver<'a>;
}
