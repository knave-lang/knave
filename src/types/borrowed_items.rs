use super::borrowed_items_sources::BorrowedItemsSources;
use super::display::TypeDisplay;
use super::pasted_type::PastedType;
use super::problems::TypeProblems;
use super::rust_types::RustTypeTable;
use super::ty::Type;
use super::type_paster::TypePaster;
use super::typed::{TypedExpr, TypedExprKind, TypedLeaf};
use super::unifier::Unifier;
use super::written_parameters::WrittenParameters;
use crate::core::{BindingArena, BindingId};
use crate::diagnostic::{Diagnostic, DiagnosticCode};

pub(super) struct ArgumentSite<'a> {
    pub callee: Option<&'a TypedExpr>,
    pub position: usize,
}

impl<'a> ArgumentSite<'a> {
    pub(super) const FIRST_POSITION: usize = 0;

    pub(super) fn of(callee: Option<&'a TypedExpr>, position: usize) -> Self {
        Self { callee, position }
    }

    pub(super) fn first_of(callee: &'a TypedExpr) -> Self {
        Self::of(Some(callee), Self::FIRST_POSITION)
    }

    pub(super) fn without_callee(position: usize) -> Self {
        Self::of(None, position)
    }

    pub(super) fn other_parameters(&self) -> Vec<Type> {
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

pub(super) struct BorrowedItemsHelp<'a> {
    written_parameters: &'a WrittenParameters,
    bindings: &'a BindingArena,
    unifier: &'a Unifier,
    rust_types: &'a RustTypeTable,
    display: TypeDisplay<'a>,
}

impl<'a> BorrowedItemsHelp<'a> {
    pub(super) fn new(sources: BorrowedItemsSources<'a>) -> Self {
        Self {
            written_parameters: sources.written_parameters,
            bindings: sources.bindings,
            unifier: sources.unifier,
            rust_types: sources.rust_types,
            display: sources.display,
        }
    }

    pub(super) fn explain(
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
            TypedExprKind::Leaf(TypedLeaf::Global(binding)) => Some(*binding),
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
        let item = self.owned_iterator_item(parameters.get(position)?)?;
        if !self.yields_borrowed(found, &item) {
            return None;
        }
        let borrowed = self.iterator_of(Type::shared(item.clone()))?;
        self.borrow_owned_items(function, &mut parameters, &item, &borrowed);
        let signature = Type::Function(kind, parameters, result);
        Some(TypePaster::paste(&self.display, &signature))
    }

    fn borrow_owned_items(
        &self,
        function: BindingId,
        parameters: &mut [Type],
        item: &Type,
        borrowed: &Type,
    ) {
        for (position, parameter) in parameters.iter_mut().enumerate() {
            if !self.written_parameters.written_at(function, position)
                && self.owned_iterator_item(parameter).as_ref() == Some(item)
            {
                *parameter = borrowed.clone();
            }
        }
    }

    fn owned_iterator_item(&self, parameter: &Type) -> Option<Type> {
        let Type::Named(binding, arguments) = parameter else {
            return None;
        };
        match arguments.as_slice() {
            [item] if self.rust_types.is_iterator(*binding) && !item.is_reference() => {
                Some(item.clone())
            }
            _ => None,
        }
    }

    fn yields_borrowed(&self, found: &Type, item: &Type) -> bool {
        match self.unifier.resolve(found) {
            Type::Named(binding, arguments) if self.rust_types.is_iterator(binding) => {
                matches!(arguments.as_slice(), [Type::Ref(_, borrowed)] if **borrowed == *item)
            }
            _ => false,
        }
    }

    fn iterator_of(&self, item: Type) -> Option<Type> {
        let iterator = self.rust_types.iterator_binding()?;
        Some(Type::Named(iterator, vec![item]))
    }
}
