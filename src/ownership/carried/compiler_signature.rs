use rustc_hash::FxHashMap;

use crate::core::RustTemplate;
use crate::types::{
    GenericId, SyntheticTemplate, TemplateTies, Type, TypedExpr, TypedExprKind, TypedLeaf,
};

pub struct CompilerSignature {
    pub parameters: Vec<Type>,
    pub result: Type,
}

impl CompilerSignature {
    const COLLECTION: usize = 0;

    pub fn of(callee: &TypedExpr) -> Option<Self> {
        let TypedExprKind::Leaf(TypedLeaf::Rust(template)) = &callee.kind else {
            return None;
        };
        let Type::Function(_, parameters, result) = &callee.ty else {
            return None;
        };
        if !Self::lends_from_the_collection(template) {
            return None;
        }
        let parts = Self::parts_of(parameters.first()?);
        let generalized = |ty: &Type| Self::generalized(ty, &parts);
        Some(Self {
            parameters: parameters.iter().map(generalized).collect(),
            result: generalized(result),
        })
    }

    fn lends_from_the_collection(template: &RustTemplate) -> bool {
        let from_the_collection = TemplateTies::new(&[Self::COLLECTION], &[]);
        !template.has_written_type()
            && SyntheticTemplate::named(&template.template)
                .is_some_and(|known| known.ties() == from_the_collection)
    }

    fn parts_of(collection: &Type) -> FxHashMap<&Type, GenericId> {
        let mut parts = FxHashMap::default();
        for (index, part) in (collection.innermost_referent().parts().into_iter()).enumerate() {
            (parts.entry(part.innermost_referent())).or_insert(GenericId::new(index));
        }
        parts
    }

    fn generalized(ty: &Type, parts: &FxHashMap<&Type, GenericId>) -> Type {
        match parts.get(ty) {
            Some(part) => Type::Generic(*part),
            None => ty.map_parts(|inner| Self::generalized(inner, parts)),
        }
    }
}
