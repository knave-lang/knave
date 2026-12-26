mod arithmetic;
mod comparison;
mod format_text;
mod formatting;
mod native_call;
mod native_table;
mod operands;
#[expect(
    clippy::disallowed_types,
    reason = "the emitted program's `Show` covers a map with any hasher"
)]
mod show;

pub use native_call::Native;
pub use native_table::{NativeRefusal, NativeSignature, NativeTable};
