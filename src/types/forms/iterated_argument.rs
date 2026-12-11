use super::{CollectionItemLookups, IteratedArgumentTyping};
use crate::diagnostic::Diagnostic;
use crate::types::borrowed_items::ArgumentSite;
use crate::types::collection_item::CollectionItem;
use crate::types::expectation::Expectation;
use crate::types::synthetic_call::SyntheticCall;
use crate::types::synthetic_signature::SyntheticSignature;
use crate::types::synthetic_template::SyntheticTemplate;
use crate::types::ty::Type;
use crate::types::typed::TypedExpr;

pub(in crate::types) struct IteratedArgument<'a> {
    parameter: &'a Type,
    site: &'a ArgumentSite<'a>,
}

impl<'a> IteratedArgument<'a> {
    pub(in crate::types) fn new(parameter: &'a Type, site: &'a ArgumentSite<'a>) -> Self {
        Self { parameter, site }
    }

    pub(in crate::types) fn iterate_collection<C: IteratedArgumentTyping>(
        &self,
        context: &mut C,
        value: TypedExpr,
    ) -> Result<TypedExpr, Diagnostic> {
        let expected = context.resolve(self.parameter);
        if value.is_written_form() || !context.is_pipeline(&expected) {
            return Ok(value);
        }
        let Some(collection_item) = Self::collection_item(context, &value.ty) else {
            return Ok(value);
        };
        let (template, item) = Self::iteration(context, &expected, collection_item.item);
        let result = context.iterator_of(item);
        let span = value.span;
        let call = context.type_synthetic_call(SyntheticCall {
            signature: SyntheticSignature {
                template,
                parameters: vec![Type::shared(collection_item.collection)],
                result,
            },
            value,
            arguments: &[],
            span,
        })?;
        context
            .fit(Expectation::plain(&expected), &call.ty, span)
            .map_err(|diagnostic| {
                context.explain_borrowed_items(self.site, &call.ty, diagnostic)
            })?;
        Ok(call)
    }

    fn iteration<C: IteratedArgumentTyping>(
        context: &C,
        expected: &Type,
        item: Type,
    ) -> (&'static str, Type) {
        match item {
            Type::Ref(_, element) if Self::expects_copied_items(context, expected, &element) => {
                (SyntheticTemplate::ITERATE_COPIED.text(), *element)
            }
            item => (SyntheticTemplate::ITERATE.text(), item),
        }
    }

    fn expects_copied_items<C: IteratedArgumentTyping>(
        context: &C,
        expected: &Type,
        element: &Type,
    ) -> bool {
        let Type::Named(_, arguments) = expected else {
            return false;
        };
        let [item] = arguments.as_slice() else {
            return false;
        };
        match context.shallow(item) {
            Type::Var(var) => context.allows_only_copy_values(var),
            item => Self::is_copy_element(context, &item, element),
        }
    }

    fn is_copy_element<C: IteratedArgumentTyping>(
        context: &C,
        item: &Type,
        element: &Type,
    ) -> bool {
        let item = context.resolve(item).without_written_lifetimes();
        context.is_copy(&item) && Self::element_is(context, element, &item)
    }

    fn element_is<C: IteratedArgumentTyping>(context: &C, element: &Type, item: &Type) -> bool {
        match (context.shallow(element), item) {
            (Type::Var(var), Type::Primitive(primitive)) => context
                .literal_kind(var)
                .is_some_and(|kind| kind.accepts(*primitive)),
            (element, item) => &context.resolve(&element).without_written_lifetimes() == item,
        }
    }

    pub(in crate::types) fn collection_item<C: CollectionItemLookups>(
        context: &C,
        ty: &Type,
    ) -> Option<CollectionItem> {
        let resolved = context.resolve(ty);
        let collection_type = match &resolved {
            Type::Ref(_, inner) | Type::Mut(_, inner) => context.resolve(inner),
            _ => resolved.clone(),
        };
        if let Type::Named(binding, arguments) = &collection_type
            && context.is_slice(*binding)
        {
            let [element] = arguments.as_slice() else {
                return None;
            };
            return Some(CollectionItem {
                item: Type::shared(context.resolve(element)),
                collection: collection_type.clone(),
            });
        }
        let collection = context.collection_of(&collection_type)?;
        let item = if collection.is_map() {
            let key = context.resolve(collection.key());
            let entry = context.resolve(collection.value());
            context.pair_of(Type::shared(key), Type::shared(entry))
        } else {
            Type::shared(context.resolve(collection.value()))
        };
        Some(CollectionItem {
            item,
            collection: collection.ty().clone(),
        })
    }
}
