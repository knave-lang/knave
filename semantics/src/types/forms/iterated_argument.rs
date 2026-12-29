use super::{
    CollectionItemLookups, CollectionItems, CopiedItems, IteratedArgumentTyping, IteratedArguments,
    SyntheticCall,
};
use crate::diagnostic::Diagnostic;
use crate::types::access::FormContext;
use crate::types::borrowed_items::ArgumentSite;
use crate::types::collection_item::CollectionItem;
use crate::types::expectation::Expectation;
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
        if value.is_written_form() {
            return Ok(value);
        }
        let Some(expected_item) = context.iterator_item(&expected) else {
            return Ok(value);
        };
        let Some(collection_item) = Self::collection_item(context, &value.ty) else {
            return Ok(value);
        };
        let copied = CopiedItems::new(expected_item, self.site);
        let (template, item) = Self::iteration(context, &copied, collection_item.item);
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
        copied: &CopiedItems<'_>,
        item: Type,
    ) -> (&'static str, Type) {
        match item {
            Type::Ref(_, element) if copied.are_expected(context, &element) => {
                (SyntheticTemplate::ITERATE_COPIED.text(), *element)
            }
            item => (SyntheticTemplate::ITERATE.text(), item),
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

impl<C: FormContext> IteratedArguments for C {
    fn iterate_argument(
        &mut self,
        parameter: &Type,
        site: &ArgumentSite<'_>,
        value: TypedExpr,
    ) -> Result<TypedExpr, Diagnostic> {
        IteratedArgument::new(parameter, site).iterate_collection(self, value)
    }
}

impl<C: CollectionItemLookups> CollectionItems for C {
    fn resolved_collection_item(&self, ty: &Type) -> Option<CollectionItem> {
        IteratedArgument::collection_item(self, ty)
    }
}
