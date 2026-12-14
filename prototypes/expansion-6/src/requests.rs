mod current;
mod kernel_form_kind;
mod lowering;
mod macros;
mod modules;
mod operations;
mod source;
mod top_level_item;

pub use current::{Current, ExpansionContext};
pub use kernel_form_kind::KernelFormKind;
pub use lowering::{BodyItemLowering, ExpressionLowering, TypeLowering};
pub use macros::{EvaluatedGlobal, MacroApplication};
pub use modules::{DeclaredDefinition, DefinitionDeclaring, ModuleLoading};
pub use operations::NameDefinition;
pub use source::Source;
pub use top_level_item::TopLevelItem;

pub trait Request {
    type Answer<'a>;
}

// `R` names the request again so that a bound `X: Handled<C>` does not put `X: Request` in the
// caller's environment, where it would shadow `X`'s own answer type (rust-lang/rust#152409).
pub trait Handled<C, R: Request = Self> {
    fn handle(self, context: &mut C) -> R::Answer<'_>;
}

pub trait ScopeChange<C> {
    fn within<T>(self, context: &mut C, body: impl FnOnce(&mut C) -> T) -> T;
}
