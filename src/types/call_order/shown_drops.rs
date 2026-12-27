use crate::types::owners::PlainDrop;
use crate::types::ty::Type;
use crate::types::typed::TypedProgram;

pub(super) struct ShownDrops<'p> {
    plain: PlainDrop<'p>,
}

impl<'p> ShownDrops<'p> {
    pub(super) fn new(program: &'p TypedProgram) -> Self {
        Self {
            plain: PlainDrop::new(program),
        }
    }

    pub(super) fn may_show(&self, dropped: &Type) -> bool {
        !matches!(dropped, Type::Function(..)) && !self.plain.is_plain(dropped)
    }

    pub(super) fn may_show_in_a_called_function(&self, dropped: &Type) -> bool {
        self.may_show(&Self::without_parts_the_caller_passes(dropped))
    }

    fn without_parts_the_caller_passes(ty: &Type) -> Type {
        match ty {
            Type::Generic(_) => Type::unit(),
            _ => ty.map_parts(Self::without_parts_the_caller_passes),
        }
    }
}
