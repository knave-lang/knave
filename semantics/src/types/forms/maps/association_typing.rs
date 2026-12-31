use crate::types::forms::{
    ChildTyping, FieldMoves, MapKeys, PathWalks, TypeFitting, UnknownResolution,
};

pub(in crate::types) trait AssociationTyping:
    ChildTyping + FieldMoves + MapKeys + PathWalks + TypeFitting + UnknownResolution
{
}

impl<C> AssociationTyping for C where
    C: ChildTyping + FieldMoves + MapKeys + PathWalks + TypeFitting + UnknownResolution
{
}
