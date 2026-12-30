use rustc_hash::FxHashMap;

use crate::core::PrimitiveType;
use crate::ownership::text::retyping::calls::passed_text::{LayerRemoval, PassedText};
use crate::ownership::text::retyping::calls::reinstantiation::Reinstantiation;
use crate::ownership::text::retyping::layers::reference_layers::ReferenceLayers;
use crate::ownership::text::retyping::slot_types::SlotTypes;
use crate::ownership::text::slot_owner::SlotOwner;
use crate::ownership::text::text_program::site::Site;
use crate::types::{CopyRules, GenericBinding, GenericId, Type, TypedExpr};

pub struct CallRetyping<'r, 'g> {
    slots: SlotTypes<'r, 'g>,
    written: &'r Type,
    decided: &'r Type,
    copies: CopyRules<'r>,
}

impl<'r, 'g> CallRetyping<'r, 'g> {
    pub fn new(
        slots: SlotTypes<'r, 'g>,
        (written, decided): (&'r Type, &'r Type),
        copies: CopyRules<'r>,
    ) -> Self {
        Self {
            slots,
            written,
            decided,
            copies,
        }
    }

    pub fn bind(
        &self,
        (call, instantiated): (Site, &Type),
        arguments: &[PassedText<'_>],
    ) -> FxHashMap<GenericId, Type> {
        let held = self.held(arguments);
        let mut bound: FxHashMap<GenericId, Type> =
            self.instance((call, instantiated), (&held, arguments));
        for (generic, ty) in held {
            bound.entry(generic).or_insert(ty);
        }
        bound
    }

    fn instance(
        &self,
        (call, instantiated): (Site, &Type),
        (held, arguments): (&FxHashMap<GenericId, Type>, &[PassedText<'_>]),
    ) -> FxHashMap<GenericId, Type> {
        GenericBinding::of(self.written, instantiated)
            .into_bound()
            .into_iter()
            .map(|(generic, ty)| {
                let variable = SlotOwner::Variable(call, generic);
                let decided = self.slots.decided(&variable, &ty);
                let bound = match held.get(&generic) {
                    Some(held) => ReferenceLayers::restored(&decided, held),
                    None => decided,
                };
                let bound = self.beside_direct_views(generic, bound, arguments);
                if ty.is_reference() {
                    (generic, bound)
                } else {
                    (generic, self.behind_its_reference(generic, bound))
                }
            })
            .collect()
    }

    fn beside_direct_views(
        &self,
        generic: GenericId,
        bound: Type,
        arguments: &[PassedText<'_>],
    ) -> Type {
        let declared = self.decided.parameters().unwrap_or_default();
        let given_a_view = (declared.iter().zip(arguments))
            .filter(|(declared, _)| **declared == Type::Generic(generic))
            .any(|(_, argument)| argument.held().without_written_lifetimes() == Type::str_ref());
        let passed_whole = declared.contains(&Type::Generic(generic));
        let has_no_size = passed_whole && bound == Type::Primitive(PrimitiveType::Str);
        if has_no_size || given_a_view && Self::ends_in_a_view(&bound) {
            Type::str_ref()
        } else {
            bound
        }
    }

    pub fn bind_closure_views(
        &self,
        bound: &mut FxHashMap<GenericId, Type>,
        arguments: &[PassedText<'_>],
    ) {
        let declared = self.decided.parameters().unwrap_or_default();
        for (declared, argument) in declared.iter().zip(arguments) {
            if let Some(Type::Generic(generic)) = declared.function_result()
                && let Some(result) = argument.held().function_result()
                && result.without_written_lifetimes() == Type::str_ref()
                && let Some(text) = bound.get_mut(generic)
                && Self::ends_in_a_view(text)
            {
                *text = Type::str_ref();
            }
        }
    }

    fn ends_in_a_view(bound: &Type) -> bool {
        match bound {
            Type::Ref(_, inner) => {
                **inner == Type::Primitive(PrimitiveType::Str) || Self::ends_in_a_view(inner)
            }
            _ => false,
        }
    }

    fn behind_its_reference(&self, generic: GenericId, bound: Type) -> Type {
        let Type::Function(_, parameters, result) = self.decided else {
            return bound;
        };
        let mut positions = parameters.iter().chain([&**result]);
        if bound == Type::str_ref() && positions.all(|position| Self::refers_to(position, generic))
        {
            Type::Primitive(PrimitiveType::Str)
        } else {
            bound
        }
    }

    fn refers_to(position: &Type, generic: GenericId) -> bool {
        match position {
            Type::Ref(_, referent) if **referent == Type::Generic(generic) => true,
            Type::Function(_, parameters, result) => (parameters.iter())
                .chain([&**result])
                .all(|part| Self::refers_to(part, generic)),
            other => !other.mentions(generic),
        }
    }

    fn held(&self, arguments: &[PassedText<'_>]) -> FxHashMap<GenericId, Type> {
        let declared = self.decided.parameters().unwrap_or_default();
        let nested = (declared.iter().zip(arguments))
            .filter(|(declared, _)| matches!(declared.referent(), Type::Named(..)))
            .map(|(declared, argument)| (declared, argument.held()));
        let (declared, held): (Vec<&Type>, Vec<&Type>) = nested.unzip();
        GenericBinding::of_each(declared, held).into_bound()
    }

    pub fn parameters(&self, bound: &FxHashMap<GenericId, Type>) -> Vec<Type> {
        (self.decided.parameters().unwrap_or_default().iter())
            .map(|declared| declared.substitute(bound))
            .collect()
    }

    pub fn retype(
        &self,
        bound: FxHashMap<GenericId, Type>,
        (callee, result): (&mut TypedExpr, &mut Type),
        arguments: &mut [PassedText<'_>],
    ) {
        let checked = callee.ty.parameters().unwrap_or_default();
        let parameters = self.parameters(&bound);
        let declared = self.decided.parameters().unwrap_or_default();
        let wanted = parameters.iter().zip(declared);
        for (index, (argument, (parameter, declared))) in
            arguments.iter_mut().zip(wanted).enumerate()
        {
            let wanted = (parameter, LayerRemoval::at(declared));
            argument.pass_to(checked.get(index), wanted, &self.copies);
        }
        let instance = Reinstantiation::new(bound);
        callee.ty = instance.of(self.decided, &callee.ty);
        if let Type::Function(_, _, declared) = self.decided {
            *result = instance.of(declared, result);
        }
    }
}
