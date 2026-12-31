use rustc_hash::FxHashSet;

use crate::core::PrimitiveType;
use crate::types::{
    StructDefinition, Type, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram, ValuelessTypes,
};

pub struct EarlyEnds<'p> {
    program: &'p TypedProgram,
}

impl<'p> EarlyEnds<'p> {
    const KNOWN_CRATES: [&'static str; 4] = ["alloc", "core", "crate", "std"];
    const ENDING_NAMES: [&'static str; 6] = [
        "Infallible",
        "abort",
        "exit",
        "handle_alloc_error",
        "panic_any",
        "resume_unwind",
    ];

    pub fn new(program: &'p TypedProgram) -> Self {
        Self { program }
    }

    pub fn may_occur_at(&self, value: &TypedExpr) -> bool {
        self.may_lack_a_value(&value.ty) || self.is_a_method_of_another_crate(value)
    }

    fn may_lack_a_value(&self, ty: &Type) -> bool {
        (self.types_within(ty).into_iter()).any(|held| {
            ValuelessTypes::new(self.program).is_valueless(held)
                || self.is_an_enum_of_another_crate(held)
        })
    }

    fn types_within<'t>(&'t self, ty: &'t Type) -> Vec<&'t Type> {
        let structs = self.program.declarations.types().structs();
        let (mut found, mut opened) = (vec![ty], FxHashSet::default());
        let mut next = 0;
        while let Some(ty) = found.get(next).copied() {
            next += 1;
            found.extend(ty.parts());
            if let Type::Named(binding, _) = ty
                && opened.insert(*binding)
            {
                found.extend(
                    structs
                        .get(*binding)
                        .into_iter()
                        .flat_map(StructDefinition::field_types),
                );
            }
        }
        found
    }

    fn is_an_enum_of_another_crate(&self, ty: &Type) -> bool {
        let enums = self.program.declarations.types().enums();
        matches!(ty, Type::Named(binding, _) if (enums.get(*binding))
            .and_then(|declared| declared.rust.as_ref())
            .is_some_and(|rust| Self::may_occur_in(&rust.path)))
    }

    fn is_a_method_of_another_crate(&self, value: &TypedExpr) -> bool {
        let traits = self.program.declarations.traits();
        matches!(value.kind, TypedExprKind::Leaf(TypedLeaf::Global(method, _))
            if (traits.methods().trait_defining(method))
                .and_then(|defining| traits.rust_paths().written(defining))
                .is_some_and(|path| Self::may_occur_in(path)))
    }

    pub fn may_occur_in(text: &str) -> bool {
        text.split(|letter: char| !letter.is_alphanumeric() && !"_:".contains(letter))
            .any(Self::may_end_at)
    }

    fn may_end_at(path: &str) -> bool {
        let segments: Vec<_> = path.trim_matches(':').split("::").collect();
        let is_known = segments.len() == 1
            || Self::KNOWN_CRATES.contains(&segments[0])
            || PrimitiveType::named_in_rust(segments[0]).is_some();
        !is_known || (segments.last()).is_some_and(|name| Self::ENDING_NAMES.contains(name))
    }
}
