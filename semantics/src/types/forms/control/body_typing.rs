use crate::types::forms::{
    AnnotationLowering, ChildTyping, CopyDemands, ExpectedChildTyping, LocalScope,
};

pub(in crate::types) trait BodyTyping:
    ChildTyping + ExpectedChildTyping + AnnotationLowering + LocalScope + CopyDemands
{
}

impl<C> BodyTyping for C where
    C: ChildTyping + ExpectedChildTyping + AnnotationLowering + LocalScope + CopyDemands
{
}
