use rustc_hash::FxHashMap;

use crate::core::BindingId;
use crate::types::fields::FieldReader;
use crate::types::ty::GenericId;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum PoolMembers {
    Group(usize),
    Alone(BindingId),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(in crate::types::field_copies) struct ReaderPool {
    members: PoolMembers,
    owner: GenericId,
    trait_binding: BindingId,
}

impl ReaderPool {
    pub(in crate::types::field_copies) fn of(
        reader: &FieldReader,
        groups: &FxHashMap<BindingId, usize>,
    ) -> Self {
        let group = groups.get(&reader.binding).copied();
        Self {
            members: group.map_or(PoolMembers::Alone(reader.binding), PoolMembers::Group),
            owner: reader.owner,
            trait_binding: reader.trait_binding,
        }
    }
}
