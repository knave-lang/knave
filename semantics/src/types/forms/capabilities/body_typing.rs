use super::{AnnotationLowering, ChildTyping, CopyDemands, ExpectedChildTyping, NamedResults};

pub(in crate::types) trait BodyTyping:
    ChildTyping + ExpectedChildTyping + AnnotationLowering + NamedResults + CopyDemands
{
}

impl<C> BodyTyping for C where
    C: ChildTyping + ExpectedChildTyping + AnnotationLowering + NamedResults + CopyDemands
{
}
