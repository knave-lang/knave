use crate::core::ReferenceKind;
use crate::ownership::text::retyping::calls::function_leaf::FunctionLeaf;
use crate::ownership::text::retyping::decided_text::DecidedText;
use crate::types::{
    Borrow, CopyRules, Type, TypedArgument, TypedExpr, TypedExprKind, TypedLeaf, TypedStructExpr,
};

#[derive(Clone, Copy)]
pub enum LayerRemoval {
    ByCoercion,
    ByDereference,
}

impl LayerRemoval {
    pub fn at(declared: &Type) -> Self {
        if declared.is_concrete() && declared.is_reference() {
            Self::ByCoercion
        } else {
            Self::ByDereference
        }
    }

    fn of(self, layers: usize) -> Borrow {
        match self {
            Self::ByCoercion => Borrow::Collapse(layers),
            Self::ByDereference => Borrow::Deref(layers),
        }
    }
}

pub struct PassedText<'a> {
    argument: &'a mut TypedArgument,
    written: Type,
}

impl<'a> PassedText<'a> {
    pub fn new(argument: &'a mut TypedArgument, written: Type) -> Self {
        Self { argument, written }
    }

    pub fn pass_to(
        &mut self,
        checked: Option<&Type>,
        (parameter, removal): (&Type, LayerRemoval),
        copies: &CopyRules<'_>,
    ) {
        if let Some(function) = FunctionLeaf::of(&mut self.argument.value) {
            return function.take_text_as(parameter);
        }
        if self.argument.borrow == Borrow::Passthrough {
            return self.pass_a_read((parameter, removal), copies);
        }
        let holds_text = DecidedText::of(&self.argument.value.ty).is_some();
        if holds_text && DecidedText::of(parameter).is_some() {
            self.pass_text(checked, (parameter, removal));
        }
    }

    fn pass_text(&mut self, checked: Option<&Type>, (parameter, removal): (&Type, LayerRemoval)) {
        self.drop_a_borrow_of_a_view(parameter);
        let surplus = Self::surplus(&self.argument.value.ty, parameter);
        let lacks_a_borrow = self.argument.borrow == Borrow::None && surplus.is_err();
        if !lacks_a_borrow
            && checked.is_some_and(|checked| Self::surplus(&self.written, checked) == surplus)
        {
            return;
        }
        self.argument.borrow = match surplus {
            Ok(0) => Borrow::None,
            Ok(extra) => removal.of(extra),
            Err(_) if self.argument.value.ty.is_reference() => {
                self.refer_to_the_reference();
                Borrow::None
            }
            Err(_) => Borrow::Shared,
        };
    }

    fn drop_a_borrow_of_a_view(&mut self, parameter: &Type) {
        let value = &mut self.argument.value;
        if *parameter == Type::str_ref()
            && let TypedExprKind::Borrow(ReferenceKind::Shared, viewed) = &value.kind
            && viewed.ty == Type::str_ref()
        {
            *value = (**viewed).clone();
            self.argument.borrow = Borrow::None;
            self.written = value.ty.clone();
        }
    }

    fn refer_to_the_reference(&mut self) {
        let value = &mut self.argument.value;
        let referring = TypedExpr {
            ty: Type::shared(value.ty.clone()),
            ..value.clone()
        };
        let referent = std::mem::replace(value, referring);
        value.kind = TypedExprKind::Borrow(ReferenceKind::Shared, Box::new(referent));
    }

    pub fn held(&self) -> &Type {
        &self.argument.value.ty
    }

    pub fn closure_mut(&mut self) -> Option<&mut TypedExpr> {
        let value = &mut self.argument.value;
        matches!(value.kind, TypedExprKind::Fn(_)).then_some(value)
    }

    pub fn held_like(&self, checked: &Type) -> Type {
        let held = &self.argument.value.ty;
        match (checked, held) {
            (Type::Mut(_, _), Type::Mut(_, _)) => held.clone(),
            (Type::Mut(lifetime, _), _) => Type::Mut(*lifetime, Box::new(held.clone())),
            _ if held.reference_depth() == checked.reference_depth() => held.clone(),
            _ => Self::behind(checked, held.referent()),
        }
    }

    fn behind(checked: &Type, held: &Type) -> Type {
        match checked {
            Type::Ref(lifetime, inner) => Type::Ref(*lifetime, Box::new(Self::behind(inner, held))),
            _ => held.clone(),
        }
    }

    fn pass_a_read(&mut self, (parameter, removal): (&Type, LayerRemoval), copies: &CopyRules<'_>) {
        if self.copies_a_stored_view() || self.passes_a_named_reference_as_it_is(parameter) {
            self.argument.borrow = Borrow::None;
            return;
        }
        let held = &self.argument.value.ty;
        if let Ok(extra) = Self::surplus(held, parameter)
            && extra > 0
            && copies.is_copy(parameter)
        {
            self.argument.borrow = removal.of(extra);
        }
    }

    fn passes_a_named_reference_as_it_is(&self, parameter: &Type) -> bool {
        let TypedExpr { kind, ty, .. } = &self.argument.value;
        let is_named = matches!(kind, TypedExprKind::Leaf(TypedLeaf::Local(_)));
        is_named && matches!(ty, Type::Ref(..)) && ty == parameter
    }

    fn copies_a_stored_view(&self) -> bool {
        let TypedExpr { kind, ty, .. } = &self.argument.value;
        let reads_a_field = matches!(kind, TypedExprKind::Struct(TypedStructExpr::Field(..)));
        reads_a_field && *ty == Type::str_ref() && self.written != *ty
    }

    fn surplus(held: &Type, wanted: &Type) -> Result<usize, usize> {
        let (held, wanted) = (held.reference_depth(), wanted.reference_depth());
        held.checked_sub(wanted).ok_or_else(|| wanted - held)
    }
}
