use super::call_site::CallSite;
use super::capture_uses::CaptureUses;
use super::closure::Closure;
use super::holdings::{HeldByName, Holdings};
use super::named_closure::NamedClosure;
use crate::core::BindingId;
use crate::types::{TypedExpr, TypedExprKind, TypedLambda, TypedStructExpr};

#[derive(Default)]
pub struct WalkedBody<'w> {
    pub closures: Vec<Closure<'w>>,
    named: Vec<NamedClosure<'w>>,
    passes_a_field: bool,
}

impl<'w> WalkedBody<'w> {
    pub fn record_call(&mut self, site: &CallSite<'w>) {
        self.passes_a_field |= Self::passes_a_field_beside_another_argument(site);
    }

    pub fn name_closure(&mut self, named: NamedClosure<'w>) {
        for closure in &mut self.closures {
            closure.name_if(named.lambda);
        }
        self.named.push(named);
    }

    pub fn named_closure(&self, name: &TypedExpr) -> Option<&NamedClosure<'w>> {
        let place = name.field_place()?;
        (self.named.iter().rev()).find(|named| named.binding == place.root)
    }

    pub fn named_before(&self, lambda: &TypedLambda) -> &[NamedClosure<'w>] {
        let captures_a_closure = (CaptureUses::in_body_of(lambda).iter())
            .any(|captured| self.names(captured.place.root()));
        if captures_a_closure { &self.named } else { &[] }
    }

    fn names(&self, binding: BindingId) -> bool {
        self.named.iter().any(|named| named.binding == binding)
    }

    pub fn held_behind_names(&self, held: Holdings) -> Holdings {
        (self.named.iter().rev()).fold(held, |held, named| {
            if held.values().any(|value| value.binding() == named.binding) {
                Holdings::from(HeldByName {
                    name: named.binding,
                    named: &named.held,
                    held,
                })
            } else {
                held
            }
        })
    }

    pub fn passes_a_field(&self) -> bool {
        self.passes_a_field
    }

    fn passes_a_field_beside_another_argument(site: &CallSite<'w>) -> bool {
        let arguments = site.arguments();
        arguments.len() > 1
            && (arguments.iter()).any(|argument| Self::is_borrowed_field(&argument.value))
    }

    fn is_borrowed_field(value: &TypedExpr) -> bool {
        value.ty.is_reference()
            && matches!(
                value.kind,
                TypedExprKind::Struct(TypedStructExpr::Field(..))
            )
    }
}
