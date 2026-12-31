mod declared_variant;
mod enum_item;
mod enum_table;
#[allow(clippy::module_inception)]
mod enums;
mod lowered_payload;
mod payload_lowering;
mod undeclared_variant;
mod unlowered_variant;
mod variant_payloads;
mod variant_shape;

pub(super) use enum_item::EnumItem;
pub use enum_table::EnumTable;
pub use enums::{EnumDefinition, VariantDefinition, VariantPayload};
pub(super) use lowered_payload::LoweredPayload;
pub(in crate::types) use payload_lowering::PayloadLowering;
pub(in crate::types) use variant_payloads::VariantPayloads;
