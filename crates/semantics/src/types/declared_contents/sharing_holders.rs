use rustc_hash::FxHashSet;

use super::field_types::FieldTypes;
use crate::core::BindingId;
use crate::types::declarations::TypeDeclarations;
use crate::types::structs::{StructDefinition, StructTable};
use crate::types::ty::Type;

pub struct SharingHolders<'d> {
    structs: &'d StructTable,
    fields: FieldTypes<'d>,
}

impl<'d> SharingHolders<'d> {
    pub fn new(declared: &'d TypeDeclarations) -> Self {
        Self {
            structs: declared.structs(),
            fields: FieldTypes::new(declared),
        }
    }

    pub fn may_hold_functions<'t>(
        &self,
        holder: BindingId,
        mut filled: impl Iterator<Item = &'t Type>,
    ) -> bool {
        filled.any(Type::holds_function) && self.include(holder, &mut FxHashSet::default())
    }

    fn include(&self, holder: BindingId, visited: &mut FxHashSet<BindingId>) -> bool {
        let structure = self.structs.get(holder);
        visited.insert(holder)
            && (structure.is_some_and(StructDefinition::shares_a_parameter)
                || (self.fields.of(holder).into_iter()).any(|part| self.occur_in(part, visited)))
    }

    fn occur_in(&self, part: &Type, visited: &mut FxHashSet<BindingId>) -> bool {
        let is_holder = matches!(part, Type::Named(holder, _) if self.include(*holder, visited));
        is_holder || (part.parts().into_iter()).any(|inner| self.occur_in(inner, visited))
    }
}

#[cfg(test)]
mod tests {
    use super::SharingHolders;
    use crate::core::BindingId;
    use crate::typed_fixtures::TypedSource;
    use crate::types::{ClosureKind, Type, TypedProgram};

    struct SharingHoldersFixture {
        program: TypedProgram,
    }

    impl SharingHoldersFixture {
        const SOURCE: &str = "
            (defstruct (duo a) :first a :last a)
            (defstruct (solo a) :item a)
            (defstruct (nest a) :in (duo a) :size int)
            (defstruct (deep a) :nests (vec (option (nest a))))
            (defenum (room a) (full (duo a)) hollow)
            (defstruct (maker a) :make (fn () (duo a)))
            (defstruct (ring a) :item int :next (option (box (ring a))))
            (defn main ())";

        fn new() -> Self {
            Self {
                program: TypedSource::expand(Self::SOURCE).typed(),
            }
        }

        fn may_hold(&self, holder: &str, filled: &Type) -> bool {
            SharingHolders::new(self.program.declarations.types())
                .may_hold_functions(self.binding(holder), std::iter::once(filled))
        }

        fn may_hold_functions(&self, holder: &str) -> bool {
            let function = Type::Function(ClosureKind::Fn, Vec::new(), Box::new(Type::str_ref()));
            self.may_hold(holder, &function)
        }

        fn binding(&self, name: &str) -> BindingId {
            let bindings = &self.program.bindings;
            let declared = |binding: &BindingId| {
                let types = self.program.declarations.types();
                types.structs().get(*binding).is_some() || types.enums().get(*binding).is_some()
            };
            (bindings.ids())
                .filter(declared)
                .find(|binding| bindings.get(*binding).name() == name)
                .expect("the fixture declares the type")
        }
    }

    #[test]
    fn a_struct_with_one_parameter_in_two_fields_shares_it() {
        assert!(SharingHoldersFixture::new().may_hold_functions("duo"));
    }

    #[test]
    fn a_struct_with_one_parameter_in_one_field_shares_none() {
        assert!(!SharingHoldersFixture::new().may_hold_functions("solo"));
    }

    #[test]
    fn a_holder_of_a_sharing_struct_shares_its_parameter() {
        let fixture = SharingHoldersFixture::new();
        for holder in ["nest", "deep", "room", "maker"] {
            assert!(fixture.may_hold_functions(holder), "{holder}");
        }
    }

    #[test]
    fn a_recursive_struct_ends_the_search() {
        assert!(!SharingHoldersFixture::new().may_hold_functions("ring"));
    }

    #[test]
    fn a_sharing_struct_of_numbers_holds_no_function() {
        assert!(!SharingHoldersFixture::new().may_hold("duo", &Type::bool()));
    }
}
