use rustc_hash::FxHashMap;

use crate::core::BindingId;
use crate::types::declarations::Declarations;
use crate::types::traits::{OpenType, TraitTable};
use crate::types::ty::{Bound, GenericId, GenericParam, Type};
use crate::types::{CandidateAnswer, GenericAnswer, OpenAnswer};

pub struct PathTraitRules<'a> {
    traits: &'a TraitTable,
    generics: &'a FxHashMap<GenericId, GenericParam>,
    path_traits: Vec<BindingId>,
}

impl<'a> PathTraitRules<'a> {
    pub fn new(
        declarations: &'a Declarations,
        generics: &'a FxHashMap<GenericId, GenericParam>,
        path: &str,
    ) -> Self {
        let traits = declarations.traits().table();
        Self {
            traits,
            generics,
            path_traits: traits.with_paths(&[path]),
        }
    }

    pub fn first_trait(&self) -> Option<BindingId> {
        self.path_traits.first().copied()
    }

    pub fn hold_for(&self, value: &Type) -> bool {
        self.hold_when(value, |_| None)
    }

    pub fn hold_when(&self, value: &Type, known: impl Fn(&Type) -> Option<bool>) -> bool {
        let generics = GenericAnswer::new(|generic, _| self.hold_for_generic(generic));
        let answer = |candidate: &Type, required: &Bound| {
            Self::known_of_compile_time_type(candidate)
                .or_else(|| known(candidate))
                .or_else(|| generics.answer(candidate, required))
        };
        self.any_satisfies(value, &answer)
    }

    pub fn hold_for_some_instance_when(
        &self,
        value: &Type,
        known: impl Fn(&Type) -> Option<bool>,
    ) -> bool {
        let open = OpenType::new(self.traits.projections()).of(value);
        let known = |part: &Type| Self::known_of_compile_time_type(part).or_else(|| known(part));
        self.any_satisfies(&open, &OpenAnswer::new(known))
    }

    fn known_of_compile_time_type(candidate: &Type) -> Option<bool> {
        matches!(candidate, Type::Primitive(primitive) if primitive.is_compile_time_only())
            .then_some(true)
    }

    fn any_satisfies(&self, value: &Type, answer: &dyn CandidateAnswer) -> bool {
        (self.path_traits.iter())
            .any(|required| (self.traits).satisfies(&Bound::plain(*required), value, answer))
    }

    fn hold_for_generic(&self, generic: GenericId) -> bool {
        self.generics.get(&generic).is_some_and(|param| {
            param.bounds.iter().any(|bound| {
                self.traits.brings(bound, &|brought| {
                    self.path_traits.contains(&brought.binding)
                })
            })
        })
    }
}
