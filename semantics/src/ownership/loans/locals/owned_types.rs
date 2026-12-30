use crate::ownership::instantiated_copies::InstantiatedCopies;
use crate::ownership::loans::type_memo::TypeMemo;
use crate::types::owners::PlainDrop;
use crate::types::{CopyRules, Type, TypedProgram};

pub struct OwnedTypes<'p> {
    copy: InstantiatedCopies<'p>,
    moved: TypeMemo,
    drops: PlainDrop<'p>,
}

impl<'p> OwnedTypes<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            copy: InstantiatedCopies::new(program),
            moved: TypeMemo::default(),
            drops: PlainDrop::new(program),
        }
    }

    pub fn move_when_read(&self, ty: &Type) -> bool {
        self.moved.answer(ty, |ty| !self.copy.is_copy(ty))
    }

    pub fn drop_plainly(&self, ty: &Type) -> bool {
        self.drops.is_plain(ty)
    }

    pub fn drop_plainly_beneath_borrows(&self, ty: &Type) -> bool {
        let mut parts = ty.parts().into_iter();
        self.drop_plainly(ty) && parts.all(|part| self.drop_plainly_beneath_borrows(part))
    }

    pub fn copy_rules(&self) -> &CopyRules<'p> {
        self.copy.rules()
    }
}
