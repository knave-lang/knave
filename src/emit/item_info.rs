use super::item_kind::ItemKind;
use super::visibility::Visibility;
use crate::core::ModuleId;

pub struct ItemInfo {
    pub module: ModuleId,
    pub name: String,
    pub kind: ItemKind,
    pub visibility: Visibility,
}
