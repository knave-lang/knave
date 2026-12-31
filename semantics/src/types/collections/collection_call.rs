use crate::core::{Expr, KeyedPath, MapOperation, Push};

pub(in crate::types) enum CollectionCall<'e> {
    Assoc(&'e KeyedPath),
    MapAt(MapOperation, &'e Expr, &'e [Expr]),
    PushAt(&'e Push),
    SetAt(&'e KeyedPath),
}
