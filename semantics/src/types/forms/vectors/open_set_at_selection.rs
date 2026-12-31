use crate::types::forms::{LiteralParameterDefaults, OpenUnknowns, UnknownResolution, VectorBases};

pub(in crate::types) trait OpenSetAtSelection:
    UnknownResolution + OpenUnknowns + VectorBases + LiteralParameterDefaults
{
}

impl<C> OpenSetAtSelection for C where
    C: UnknownResolution + OpenUnknowns + VectorBases + LiteralParameterDefaults
{
}
