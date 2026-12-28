use std::rc::Rc;

use crate::core::{BindingId, FieldLabel};
use crate::diagnostic::Diagnostic;
use crate::source::Span;
use crate::types::GenericAnswer;
use crate::types::access::BindingAccess;
use crate::types::collection::Collection;
use crate::types::declarations::{Declarations, DeclaredTypes};
use crate::types::forms::{
    BoxCoercion, BoxedTypes, CollectionLookups, CopyValues, IteratorItems, IteratorShapes,
    MapKeyTraits, MissingTraitReports, OptionShapes, PairParts, PairShapes, ReferentCollections,
    ShallowResolution, SliceShapes, StructBases, StructDeclarations, TraitSatisfaction, TrySources,
    VectorShapes,
};
use crate::types::positional_read::{PairPart, PositionalRead};
use crate::types::prelude_types::PreludeTypes;
use crate::types::problems::TypeProblems;
use crate::types::structs::StructDefinition;
use crate::types::try_source::TrySource;
use crate::types::ty::{Bound, Type};
use crate::types::typed::TypedExpr;
use crate::types::written_parameters::{WrittenExtent, WrittenParts};

pub(in crate::types) trait DeclarationAccess {
    fn declarations(&self) -> &Declarations;
    fn prelude_types(&self) -> PreludeTypes<'_>;
}

impl<C: DeclarationAccess> VectorShapes for C {
    fn nested_vector_of(&self, depth: usize, element: &Type) -> Type {
        self.prelude_types().nested_vector_of(depth, element)
    }
}

impl<C: DeclarationAccess> IteratorShapes for C {
    fn iterator_of(&self, item: Type) -> Type {
        self.prelude_types().iterator_type(item)
    }
}

impl<C: DeclarationAccess> OptionShapes for C {
    fn option_of(&self, value: Type) -> Type {
        self.prelude_types().option_type(value)
    }
}

impl<C: DeclarationAccess> SliceShapes for C {
    fn slice_of(&self, element: Type) -> Type {
        self.prelude_types().slice_of(element)
    }
}

impl<C: DeclarationAccess> IteratorItems for C {
    fn iterator_item<'t>(&self, ty: &'t Type) -> Option<&'t Type> {
        self.prelude_types().iterator_item(ty)
    }
}

impl<C: DeclarationAccess> PairShapes for C {
    fn pair_of(&self, first: Type, second: Type) -> Type {
        self.prelude_types().pair_of(first, second)
    }
}

impl<C: DeclarationAccess + CopyValues> PairParts for C {
    fn pair_part(&self, read: &PositionalRead, pair: &Type) -> Option<PairPart> {
        read.pair_part(pair, &self.declarations().types().rust_types)
    }

    fn read_part(&self, part: PairPart, pair: TypedExpr) -> TypedExpr {
        part.read(pair, |part| self.holds_copy_value(part))
    }
}

impl<C: DeclarationAccess> CollectionLookups for C {
    fn collection_of(&self, ty: &Type) -> Option<Collection> {
        Collection::of(ty, &self.declarations().types().rust_types)
    }
}

impl<C: DeclarationAccess> ReferentCollections for C {
    fn collection_of_referent(&self, ty: &Type) -> Option<Collection> {
        Collection::of_referent(ty, &self.declarations().types().rust_types)
    }
}

impl<C: DeclarationAccess + BindingAccess> MapKeyTraits for C {
    fn key_traits(&self, map: &Collection) -> Rc<[BindingId]> {
        let maps = self.declarations().types().rust_types.maps();
        maps.key_traits(map.kind(), self.bindings())
            .expect("the prelude states the traits of a map's keys")
    }
}

impl<C: DeclarationAccess> BoxedTypes for C {
    fn is_box(&self, ty: &Type) -> bool {
        self.declarations().types().is_box(ty)
    }

    fn boxed_object(&self, ty: &Type) -> Option<BindingId> {
        self.declarations().types().boxed_object(ty)
    }
}

impl<C: DeclarationAccess> TrySources for C {
    fn try_source(&self, operand: &Type) -> Option<TrySource> {
        TrySource::of(operand, self.declarations().types())
    }
}

impl<C: DeclarationAccess> TraitSatisfaction for C {
    fn trait_at_path(&self, path: &str) -> Option<BindingId> {
        let table = &self.declarations().traits().table;
        table.with_paths(&[path]).first().copied()
    }

    fn satisfies(&self, bound: &Bound, implementor: &Type) -> bool {
        let table = &self.declarations().traits().table;
        table.satisfies(bound, implementor, &GenericAnswer::never())
    }

    fn fitting_arguments(&self, bound: &Bound, implementor: &Type) -> Vec<Type> {
        let rows = self.declarations().traits().table.rows(bound.binding);
        (rows.fitting_rows(bound, implementor).into_iter())
            .map(|row| row.argument)
            .collect()
    }
}

impl<C: DeclarationAccess + MissingTraitReports> BoxCoercion for C {
    fn require_boxed_trait(&mut self, trait_binding: BindingId, boxed: &Type, span: Span) {
        let bound = Bound::plain(trait_binding);
        if !self.satisfies(&bound, boxed) {
            self.report_missing_trait(&bound, boxed, span);
        }
    }
}

impl<C: DeclarationAccess + ShallowResolution> StructDeclarations for C {
    fn instantiated_fields(&self, binding: BindingId, arguments: &[Type]) -> Vec<(Rc<str>, Type)> {
        self.declarations()
            .types()
            .structs
            .get(binding)
            .map(|definition| definition.instantiated_fields(arguments))
            .unwrap_or_default()
    }

    fn written_fields(&self, binding: BindingId, arguments: WrittenExtent) -> WrittenParts {
        let definition = self.declarations().types().structs.get(binding);
        let declared = definition.map_or_else(Vec::new, StructDefinition::field_types);
        WrittenParts::of_declared(&declared, arguments)
    }

    fn is_struct(&self, binding: BindingId) -> bool {
        DeclaredTypes::new(self.declarations().types()).is_struct(binding)
    }

    fn names_struct(&self, ty: &Type) -> bool {
        matches!(self.shallow(ty), Type::Named(binding, _) if self.is_struct(binding))
    }

    fn structs_with_fields(&self, fields: &[&FieldLabel]) -> Vec<BindingId> {
        let declares_every_field = |definition: &StructDefinition| {
            fields
                .iter()
                .all(|label| definition.field(&label.name).is_some())
        };
        (self.declarations().types().structs.iter())
            .filter(|(_, definition)| declares_every_field(definition))
            .map(|(binding, _)| binding)
            .collect()
    }
}

impl<C: DeclarationAccess + ShallowResolution> StructBases for C {
    fn explain_struct_base(&self, error: Diagnostic, base: &Type) -> Diagnostic {
        if self.names_struct(base) {
            error.with_help(TypeProblems::struct_base_help())
        } else {
            error
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::types::Type;
    use crate::types::collected_program_fixture::CollectedProgramFixture;
    use crate::types::forms::{BoxedTypes, StructDeclarations};

    #[test]
    fn only_the_box_of_the_prelude_is_a_box() {
        let mut fixture = CollectedProgramFixture::new("(defn main ())");
        let checker = fixture.checker();
        let rust_types = checker.declarations.types().rust_types();
        let box_binding = rust_types
            .box_binding()
            .expect("the prelude declares a box");
        let session = checker.session();
        assert!(session.is_box(&Type::Named(box_binding, vec![Type::bool()])));
        assert!(!session.is_box(&Type::bool()));
    }

    #[test]
    fn only_a_struct_type_names_a_struct() {
        let mut fixture =
            CollectedProgramFixture::new("(defstruct plotted-point :x i64) (defn main ())");
        let plotted_point = fixture.type_named("plotted-point");
        let session = fixture.checker().session();
        assert!(session.names_struct(&plotted_point));
        assert!(!session.names_struct(&Type::bool()));
    }
}
