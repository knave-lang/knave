use super::borrowed_items_sources::BorrowedItemsSources;
use crate::core::{BindingArena, BindingId};
use crate::diagnostic::{Diagnostic, DiagnosticCode};
use crate::types::problems::TypeProblems;
use crate::types::rust_types::{Pipelines, RustTypeTable};
use crate::types::signatures::WrittenParameters;
use crate::types::ty::{PastedType, Type, TypeDisplay, TypePaster};
use crate::types::typed::{TypedExpr, TypedExprKind, TypedLeaf};
use crate::types::unification::Unifier;

pub(in crate::types) struct ArgumentSite<'a> {
    pub callee: Option<&'a TypedExpr>,
    pub position: usize,
}

impl<'a> ArgumentSite<'a> {
    pub(in crate::types) const FIRST_POSITION: usize = 0;

    pub(in crate::types) fn of(callee: Option<&'a TypedExpr>, position: usize) -> Self {
        Self { callee, position }
    }

    pub(in crate::types) fn first_of(callee: &'a TypedExpr) -> Self {
        Self::of(Some(callee), Self::FIRST_POSITION)
    }

    pub(in crate::types) fn without_callee(position: usize) -> Self {
        Self::of(None, position)
    }

    pub(in crate::types) fn other_parameters(&self) -> Vec<Type> {
        let parameters = self.callee.and_then(|callee| callee.ty.parameters());
        parameters
            .into_iter()
            .flatten()
            .enumerate()
            .filter(|(position, _)| *position != self.position)
            .map(|(_, parameter)| parameter.clone())
            .collect()
    }
}

pub(in crate::types) struct BorrowedItemsHelp<'a> {
    written_parameters: &'a WrittenParameters,
    bindings: &'a BindingArena,
    unifier: &'a Unifier,
    rust_types: &'a RustTypeTable,
    display: TypeDisplay<'a>,
}

impl<'a> BorrowedItemsHelp<'a> {
    pub(in crate::types) fn new(sources: BorrowedItemsSources<'a>) -> Self {
        Self {
            written_parameters: sources.written_parameters,
            bindings: sources.bindings,
            unifier: sources.unifier,
            rust_types: sources.rust_types,
            display: sources.display,
        }
    }

    pub(in crate::types) fn explain(
        &self,
        site: &ArgumentSite<'_>,
        found: &Type,
        diagnostic: Diagnostic,
    ) -> Diagnostic {
        if diagnostic.code() != Some(&DiagnosticCode::MISMATCHED_TYPES) {
            return diagnostic;
        }
        match self.signature_help(site, found) {
            Some(help) => diagnostic.with_help(help),
            None => diagnostic,
        }
    }

    fn signature_help(&self, site: &ArgumentSite<'_>, found: &Type) -> Option<String> {
        let callee = site.callee?;
        let function = Self::called_function(callee)?;
        if self.written_parameters.written_at(function, site.position) {
            return None;
        }
        let signature = self.borrowing_signature(callee, function, site.position, found)?;
        let name = self.bindings.get(function).name();
        Some(TypeProblems::borrowed_items_help(name, &signature))
    }

    fn called_function(callee: &TypedExpr) -> Option<BindingId> {
        match &callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(binding, _)) => Some(*binding),
            _ => None,
        }
    }

    fn borrowing_signature(
        &self,
        callee: &TypedExpr,
        function: BindingId,
        position: usize,
        found: &Type,
    ) -> Option<PastedType> {
        let Type::Function(kind, mut parameters, result) = self.unifier.resolve(&callee.ty) else {
            return None;
        };
        let parameter = parameters.get(position)?;
        let item = self.owned_iterator_item(parameter)?.clone();
        if !self.yields_borrowed(found, &item) {
            return None;
        }
        self.borrow_owned_items(function, &mut parameters, &item);
        let signature = Type::Function(kind, parameters, result);
        Some(TypePaster::paste_as_code(&self.display, &signature))
    }

    fn borrow_owned_items(&self, function: BindingId, parameters: &mut [Type], item: &Type) {
        for (position, parameter) in parameters.iter_mut().enumerate() {
            if !self.written_parameters.written_at(function, position)
                && self.owned_iterator_item(parameter) == Some(item)
            {
                self.borrow_yielded_item(parameter);
            }
        }
    }

    fn borrow_yielded_item(&self, iterator: &mut Type) {
        let Type::Named(binding, arguments) = iterator else {
            return;
        };
        let yielded = self.rust_types.yielded_position(*binding);
        if let Some(item) = yielded.and_then(|position| arguments.get_mut(position)) {
            *item = Type::shared(item.clone());
        }
    }

    fn owned_iterator_item<'t>(&self, parameter: &'t Type) -> Option<&'t Type> {
        self.yielded_item(parameter)
            .filter(|item| !item.is_reference())
    }

    fn yields_borrowed(&self, found: &Type, item: &Type) -> bool {
        let found = self.unifier.resolve(found);
        matches!(self.yielded_item(&found), Some(Type::Ref(_, borrowed)) if **borrowed == *item)
    }

    fn yielded_item<'t>(&self, ty: &'t Type) -> Option<&'t Type> {
        Pipelines::new(self.rust_types).yielded_item(ty)
    }
}

#[cfg(test)]
mod tests {
    use super::{BorrowedItemsHelp, BorrowedItemsSources};
    use crate::types::declarations::DeclarationsFixture;
    use crate::types::signatures::WrittenParameters;
    use crate::types::ty::{Type, TypeDisplay};
    use crate::types::unification::Unifier;

    struct ItemsFixture {
        declared: DeclarationsFixture,
        written_parameters: WrittenParameters,
        unifier: Unifier,
    }

    impl ItemsFixture {
        const PROGRAM: &'static str = r#"
            (deftype (tagged tag (item yielded)) (rust "impl Tagged<{0}, Item = {1}>"))
            (defn main ())"#;

        fn new() -> Self {
            Self {
                declared: DeclarationsFixture::new(Self::PROGRAM),
                written_parameters: WrittenParameters::default(),
                unifier: Unifier::default(),
            }
        }

        fn help(&self) -> BorrowedItemsHelp<'_> {
            let bindings = self.declared.program_bindings();
            BorrowedItemsHelp::new(BorrowedItemsSources {
                written_parameters: &self.written_parameters,
                bindings,
                unifier: &self.unifier,
                rust_types: self.declared.types().rust_types(),
                display: TypeDisplay::new(bindings, self.declared.generics()),
            })
        }

        fn iterator_of(&self, item: Type) -> Type {
            Type::Named(self.declared.rust_type_named("iterator"), vec![item])
        }

        fn tagged_of(&self, item: Type) -> Type {
            let tagged = self.declared.rust_type_named("tagged");
            Type::Named(tagged, vec![Type::unit(), item])
        }

        fn option_of(&self, item: Type) -> Type {
            Type::Named(self.declared.type_named("option"), vec![item])
        }

        fn has_owned_item(&self, parameter: &Type) -> bool {
            self.help().owned_iterator_item(parameter) == Some(&Type::bool())
        }
    }

    #[test]
    fn only_an_iterator_of_values_has_an_owned_item() {
        let fixture = ItemsFixture::new();
        let borrow = Type::shared(Type::bool());
        assert!(fixture.has_owned_item(&fixture.iterator_of(Type::bool())));
        assert!(!fixture.has_owned_item(&fixture.iterator_of(borrow)));
        assert!(!fixture.has_owned_item(&fixture.option_of(Type::bool())));
    }

    #[test]
    fn an_owned_item_sits_at_the_marked_parameter() {
        let fixture = ItemsFixture::new();
        assert!(fixture.has_owned_item(&fixture.tagged_of(Type::bool())));
    }

    #[test]
    fn only_an_iterator_yields_borrowed_items() {
        let fixture = ItemsFixture::new();
        let yields = |found: Type| fixture.help().yields_borrowed(&found, &Type::bool());
        let borrowed = Type::shared(Type::bool());
        assert!(yields(fixture.iterator_of(borrowed.clone())));
        assert!(!yields(fixture.iterator_of(Type::shared(Type::unit()))));
        assert!(!yields(fixture.option_of(borrowed)));
    }

    #[test]
    fn a_borrow_reaches_only_the_yielded_item() {
        let fixture = ItemsFixture::new();
        let mut parameter = fixture.tagged_of(Type::bool());
        fixture.help().borrow_yielded_item(&mut parameter);
        assert_eq!(parameter, fixture.tagged_of(Type::shared(Type::bool())));
    }
}
