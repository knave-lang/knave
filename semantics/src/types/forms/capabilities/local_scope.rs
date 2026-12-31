use crate::core::BindingId;
use crate::types::generalization::EnclosingScope;
use crate::types::ty::Type;
use crate::types::typed::TypedPattern;
use crate::types::written_parameters::WrittenExtent;

pub(in crate::types) trait LocalScope {
    fn bind_local(&mut self, binding: BindingId, ty: Type, extent: WrittenExtent);
}

pub(in crate::types) trait NamedResults: LocalScope {
    fn enclosing_macro_scope(&self) -> Option<EnclosingScope>;
    fn settled_result(&mut self, ty: &Type, enclosing: &EnclosingScope) -> Option<Type>;

    fn settle_names_of(&mut self, pattern: &TypedPattern, enclosing: &EnclosingScope) {
        for binder in pattern.binders() {
            if let Some(settled) = self.settled_result(&binder.ty, enclosing) {
                self.bind_local(binder.binding, settled, WrittenExtent::Nowhere);
            }
        }
    }
}
