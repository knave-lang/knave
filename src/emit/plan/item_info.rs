use super::item_kind::ItemKind;
use crate::core::ModuleId;
use crate::emit::visibility::Visibility;

pub struct ItemInfo {
    pub module: ModuleId,
    pub name: String,
    pub kind: ItemKind,
    pub visibility: Visibility,
}
