use std::collections::BTreeMap;

use knave_expand::mangle::NameMangler;
use knave_expand::value_name::ValueName;
use rustc_hash::FxHashSet;

use super::copy_key::CopyKey;
use crate::core::BindingId;
use crate::types::passing::ParameterNames;
use crate::types::ty::{GenericId, Type};
use crate::types::typed::TypedProgram;

pub(super) struct CopyName<'p> {
    program: &'p TypedProgram,
}

type OwnerRank = Vec<(String, usize, String)>;

impl<'p> CopyName<'p> {
    const FIRST_NUMBER: usize = 1;
    const WORD_SEPARATOR: &'static str = "_";

    pub(super) fn new(program: &'p TypedProgram) -> Self {
        Self { program }
    }

    pub(super) fn of_each(&self, keys: &[CopyKey]) -> Vec<String> {
        let mut spelled: BTreeMap<(BindingId, String), Vec<usize>> = BTreeMap::new();
        for (position, key) in keys.iter().enumerate() {
            let group = spelled.entry((key.reader(), self.spelled(key)));
            group.or_default().push(position);
        }
        let unique: FxHashSet<String> = (spelled.iter())
            .filter(|(_, group)| group.len() == 1)
            .map(|((_, name), _)| name.clone())
            .collect();
        let mut names = vec![String::new(); keys.len()];
        for ((_, name), mut group) in spelled {
            group.sort_by_cached_key(|position| self.rank(&keys[*position]));
            for (position, given) in group.iter().zip(Self::given(&name, group.len(), &unique)) {
                names[*position] = ValueName::new(given).guarded();
            }
        }
        names
    }

    fn given(name: &str, count: usize, unique: &FxHashSet<String>) -> Vec<String> {
        if count == 1 {
            return vec![name.to_string()];
        }
        (Self::FIRST_NUMBER..)
            .map(|number| format!("{name}_{number}"))
            .filter(|numbered| !unique.contains(numbered))
            .take(count)
            .collect()
    }

    fn spelled(&self, key: &CopyKey) -> String {
        let reader = std::iter::once(self.word(key.reader()));
        let owners = key.owners().iter().map(|owner| self.type_words(owner));
        reader
            .chain(owners)
            .collect::<Vec<_>>()
            .join(Self::WORD_SEPARATOR)
    }

    fn word(&self, binding: BindingId) -> String {
        let name = self.program.bindings.get(binding).name();
        NameMangler::value_name(name).words().to_string()
    }

    fn type_words(&self, spelled: &Type) -> String {
        let head = match spelled {
            Type::Named(binding, _) | Type::TraitObject(binding) => self.word(*binding),
            Type::Primitive(primitive) => Self::primitive_word(primitive.names().shown()),
            Type::Ref(..) => "ref".to_string(),
            Type::Mut(..) => "mut".to_string(),
            Type::Function(..) => "fn".to_string(),
            Type::Generic(argument) => Self::open_argument_word(*argument),
            Type::Var(_) => unreachable!("a copy key numbers each open argument"),
        };
        let parts = spelled.parts().into_iter();
        let words = std::iter::once(head).chain(parts.map(|part| self.type_words(part)));
        words.collect::<Vec<_>>().join(Self::WORD_SEPARATOR)
    }

    fn open_argument_word(argument: GenericId) -> String {
        let position = argument.open_argument_position();
        ParameterNames::at(position.expect("a copy key numbers each open argument"))
    }

    fn primitive_word(shown: &str) -> String {
        let words = shown.split(|character: char| !character.is_alphanumeric());
        let words: Vec<&str> = words.filter(|word| !word.is_empty()).collect();
        words.join(Self::WORD_SEPARATOR)
    }

    fn rank(&self, key: &CopyKey) -> OwnerRank {
        key.owners()
            .iter()
            .map(|owner| self.owner_rank(owner))
            .collect()
    }

    fn owner_rank(&self, owner: &Type) -> (String, usize, String) {
        let declared = self.program.modules.iter().find_map(|module| {
            let mut structs = module.structs.iter();
            let position = structs
                .position(|binding| matches!(owner, Type::Named(named, _) if named == binding))?;
            Some((module.path.as_str().to_string(), position))
        });
        let (path, position) = declared.unwrap_or_default();
        (path, position, self.type_words(owner))
    }
}
