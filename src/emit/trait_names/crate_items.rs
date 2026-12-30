use std::iter;

use super::standard_rust::StandardRust;
use crate::core::{BindingId, ParsedTemplate, Piece};
use crate::types::{Bound, RustDefinedTypes, RustType, Type, TypedProgram};

pub(super) struct CrateItems<'p> {
    program: &'p TypedProgram,
}

impl<'p> CrateItems<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self { program }
    }

    pub fn may_be_in(&self, ty: &Type) -> bool {
        self.may_include(ty) || (ty.parts().into_iter()).any(|part| self.may_be_in(part))
    }

    pub fn may_include_the_trait(&self, binding: BindingId) -> bool {
        let traits = self.program.declarations.traits();
        let emitted = traits.table().inclusions().innermost(binding);
        (traits.rust_paths().written(emitted))
            .is_some_and(|path| !StandardRust::surely_holds_all_of(path))
    }

    fn may_include(&self, ty: &Type) -> bool {
        match ty {
            Type::Named(binding, _) => {
                (self.rust_types().get(*binding)).is_some_and(Self::may_define)
            }
            Type::TraitObject(binding) => self.may_define_a_part_of_the_trait(*binding),
            Type::Generic(_) => self.may_exist(),
            Type::Var(_)
            | Type::Primitive(_)
            | Type::Function(..)
            | Type::Ref(..)
            | Type::Mut(..) => false,
        }
    }

    fn may_define_a_part_of_the_trait(&self, binding: BindingId) -> bool {
        let table = self.program.declarations.traits().table();
        table.brings(&Bound::plain(binding), &|bound| {
            self.may_include_the_trait(bound.binding)
        })
    }

    fn may_exist(&self) -> bool {
        let mut trait_paths = self
            .program
            .declarations
            .traits()
            .rust_paths()
            .all_written();
        self.rust_types().all().any(Self::may_define)
            || trait_paths.any(|path| !StandardRust::surely_holds_all_of(path))
    }

    fn may_define(rust_type: &RustType) -> bool {
        let clauses = rust_type.clauses.iter().map(|(_, template)| template);
        iter::once(&rust_type.template)
            .chain(clauses)
            .any(|template| !Self::is_surely_standard(template))
    }

    fn is_surely_standard(template: &ParsedTemplate) -> bool {
        (template.pieces().iter()).all(|piece| match piece {
            Piece::Literal(text) => StandardRust::surely_holds_all_of(text),
            _ => true,
        })
    }

    fn rust_types(&self) -> RustDefinedTypes<'p> {
        RustDefinedTypes::new(self.program.declarations.types().rust_types())
    }
}
