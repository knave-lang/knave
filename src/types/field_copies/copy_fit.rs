use rustc_hash::{FxHashMap, FxHashSet};

use super::copy_sites::CopySites;
use super::copying_reader::CopyingReader;
use crate::core::BindingId;
use crate::types::program_definitions::ProgramDefinitions;
use crate::types::ty::{GenericId, Type};
use crate::types::typed::{TypedDefinition, TypedProgram};

pub(in crate::types) struct CopyFit<'p> {
    program: &'p TypedProgram,
    definitions: FxHashMap<BindingId, &'p TypedDefinition>,
}

impl<'p> CopyFit<'p> {
    pub(in crate::types) fn new(program: &'p TypedProgram) -> Self {
        let copies = &program.ownership.field_copies;
        let copied = copies.copies();
        let definitions = ProgramDefinitions::new(program)
            .iter()
            .filter(|known| copies.is_copied(known.binding) || copied.contains(&known.binding))
            .map(|definition| (definition.binding, definition));
        Self {
            program,
            definitions: definitions.collect(),
        }
    }

    pub(in crate::types) fn misfits(&self) -> FxHashSet<BindingId> {
        if self.definitions.is_empty() {
            return FxHashSet::default();
        }
        (ProgramDefinitions::new(self.program).iter())
            .filter(|caller| self.reader(caller.binding).is_none())
            .flat_map(|caller| CopySites::of(&caller.value))
            .filter(|(callee, site)| self.is_misfit(*callee, site))
            .map(|(callee, _)| callee)
            .collect()
    }

    pub(super) fn copy_at(&self, callee: BindingId, site: &Type) -> Option<BindingId> {
        let reader = CopyingReader::new(self.program, self.reader(callee)?);
        (self.program.ownership.field_copies).find(&reader.key_at(site)?)
    }

    fn reader(&self, binding: BindingId) -> Option<&'p TypedDefinition> {
        let definition = self.definitions.get(&binding).copied()?;
        let copies = &self.program.ownership.field_copies;
        copies.is_copied(binding).then_some(definition)
    }

    fn is_misfit(&self, callee: BindingId, site: &Type) -> bool {
        let Some(definition) = self.reader(callee) else {
            return false;
        };
        let reader = CopyingReader::new(self.program, definition);
        match reader.key_at(site) {
            Some(key) => {
                let copy = self.program.ownership.field_copies.find(&key);
                let checked = copy.and_then(|copy| self.definitions.get(&copy));
                checked.is_some_and(|copy| !Self::fits(copy, reader.type_at(site)))
            }
            None => !reader.lacks_field_at(site),
        }
    }

    fn fits(copy: &TypedDefinition, wanted: Option<Type>) -> bool {
        wanted.is_some_and(|wanted| {
            if wanted.is_concrete() {
                Fitting::default().fits(&copy.scheme.body, &wanted)
            } else {
                !Self::leaves_result_open(&wanted)
            }
        })
    }

    fn leaves_result_open(wanted: &Type) -> bool {
        matches!(wanted, Type::Function(_, parameters, result)
            if !result.is_concrete() && parameters.iter().all(Type::is_concrete))
    }
}

#[derive(Default)]
struct Fitting {
    known: FxHashMap<GenericId, Type>,
}

impl Fitting {
    fn fits(&mut self, copy: &Type, site: &Type) -> bool {
        match copy {
            Type::Generic(generic) => {
                let known = self.known.entry(*generic).or_insert_with(|| site.clone());
                known == site
            }
            _ => copy.shares_head_with(site) && self.parts_fit(copy, site),
        }
    }

    fn parts_fit(&mut self, copy: &Type, site: &Type) -> bool {
        let mut parts = copy.parts().into_iter().zip(site.parts());
        parts.all(|(part, passed)| self.fits(part, passed))
    }
}
