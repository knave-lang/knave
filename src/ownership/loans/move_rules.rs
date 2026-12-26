use std::rc::Rc;

use rustc_hash::FxHashSet;

use super::moving::Moving;
use super::type_memo::TypeMemo;
use crate::core::BindingId;
use crate::ownership::instantiated_copies::InstantiatedCopies;
use crate::ownership::undivided_values::UndividedValues;
use crate::ownership::update_bases::UpdateBases;
use crate::types::{Destructors, Type, TypeDeclarations, TypedExpr, TypedProgram};

pub struct MoveRules<'p> {
    types: &'p TypeDeclarations,
    copy: InstantiatedCopies<'p>,
    moved: TypeMemo,
    moved_with_copied_closures: TypeMemo,
    destroyed: FxHashSet<BindingId>,
}

impl<'p> MoveRules<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            types: program.declarations.types(),
            copy: InstantiatedCopies::new(program),
            moved: TypeMemo::default(),
            moved_with_copied_closures: TypeMemo::default(),
            destroyed: Destructors::new(program.declarations.traits()).types(),
        }
    }

    pub fn types(&self) -> &'p TypeDeclarations {
        self.types
    }

    pub fn moves(&self, ty: &Type) -> bool {
        self.moved.answer(ty, |ty| !self.copy.is_copy(ty))
    }

    pub fn moving(&self, ty: &Type) -> Option<Moving> {
        self.moves(ty).then(|| {
            if ty.holds_function() && !self.moves_with_copied_closures(ty) {
                Moving::WithItsClosures
            } else {
                Moving::Always
            }
        })
    }

    fn moves_with_copied_closures(&self, ty: &Type) -> bool {
        (self.moved_with_copied_closures).answer(ty, |ty| !self.copy.is_copy_with_its_closures(ty))
    }

    pub fn update_bases(&self) -> UpdateBases<'_> {
        UpdateBases::new(self.types.structs(), self.copy.rules())
    }

    pub fn undivided_depth(&self, read: &TypedExpr, part: &[Rc<str>]) -> Option<usize> {
        UndividedValues::new(self.types, &self.destroyed)
            .around_part(&read.field_place()?, read, part)
            .map(|value| value.depth)
    }

    pub fn is_undivided(&self, read: &TypedExpr, part: &[Rc<str>]) -> bool {
        self.undivided_depth(read, part).is_some()
    }
}
