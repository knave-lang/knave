use crate::core::BindingId;
use crate::ownership::call_ties::CallTies;
use crate::types::{PassedCall, Type, TypedExpr};

pub struct StoredValue<'p> {
    pub target: BindingId,
    pub value: &'p TypedExpr,
    pub is_an_item: bool,
    holder: &'p Type,
}

impl StoredValue<'_> {
    pub fn is_built_here(&self) -> bool {
        self.is_built_by(self.value)
    }

    fn is_built_by(&self, value: &TypedExpr) -> bool {
        PassedCall::of(value).is_some_and(|call| {
            self.is_held_alike(&value.ty)
                || (call.arguments.first())
                    .is_some_and(|argument| self.is_built_by(&argument.value))
        })
    }

    fn is_held_alike(&self, ty: &Type) -> bool {
        let (Type::Named(holder, items), Type::Named(built, held)) = (self.holder, ty) else {
            return false;
        };
        holder == built
            && (items.iter().zip(held)).all(|(item, held)| item.referent() == held.referent())
    }
}

pub struct CallArguments<'c, 'p> {
    ties: &'c dyn CallTies,
    call: &'c PassedCall<'p>,
}

impl<'c, 'p> CallArguments<'c, 'p> {
    pub fn new(ties: &'c dyn CallTies, call: &'c PassedCall<'p>) -> Self {
        Self { ties, call }
    }

    pub fn stored(&self) -> Vec<StoredValue<'p>> {
        (self.ties.stores(self.call.callee).into_iter())
            .filter_map(|store| {
                let target = &self.call.arguments.get(store.target)?.value;
                let value = &self.call.arguments.get(store.value)?.value;
                let holder = target.ty.referent();
                Some(StoredValue {
                    target: target.field_place()?.root,
                    value,
                    is_an_item: holder.contains(&value.ty) && *holder != value.ty,
                    holder,
                })
            })
            .collect()
    }
}
