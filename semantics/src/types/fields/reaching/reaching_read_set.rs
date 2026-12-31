use super::reaching_read::ReachingRead;
use crate::types::fields::ReadRefusal;
use crate::types::ty::{SpelledApart, Type, TypeDisplay};
use crate::types::typed::TypedProgram;

pub(in crate::types) struct ReachingReadSet(Vec<ReachingRead>);

impl ReachingReadSet {
    pub(in crate::types) fn new(reads: Vec<ReachingRead>) -> Self {
        Self(reads)
    }

    pub(in crate::types) fn distinct(&self) -> Vec<&ReachingRead> {
        let mut found: Vec<&ReachingRead> = Vec::new();
        for reached in &self.0 {
            if !found.iter().any(|known| known.read == reached.read) {
                found.push(reached);
            }
        }
        found
    }

    pub(in crate::types) fn differ(&self) -> bool {
        self.distinct().len() > 1
    }

    pub(in crate::types) fn function_refusal(&self) -> Option<ReadRefusal> {
        let functions: Vec<&Type> = (self.reads())
            .filter(|read| Self::is_function(read))
            .collect();
        if functions.is_empty() {
            return None;
        }
        let is_wrapped =
            (self.reads()).any(|read| functions.iter().any(|function| Self::wraps(read, function)));
        Some(if is_wrapped {
            ReadRefusal::FunctionBesideWrapper
        } else {
            ReadRefusal::Function
        })
    }

    fn reads(&self) -> impl Iterator<Item = &Type> {
        self.0.iter().map(|reached| &reached.read.read)
    }

    fn is_function(read: &Type) -> bool {
        matches!(read, Type::Function(..))
    }

    fn wraps(read: &Type, function: &Type) -> bool {
        !Self::is_function(read)
            && (read.parts().into_iter())
                .any(|part| part == function || Self::wraps(part, function))
    }

    pub(in crate::types) fn shown(&self, program: &TypedProgram) -> Vec<(String, String)> {
        let listed = self.listed_by_owner();
        let reads: Vec<&Type> = listed.iter().map(|(_, read)| *read).collect();
        let display = SpelledApart::new(TypeDisplay::new(&program.bindings, &program.generics))
            .spelling(&reads, |display, shown| display.show(shown));
        let mut shown: Vec<(String, String)> = Vec::new();
        for (owner, read) in listed {
            let line = (display.show(&owner), display.show(read));
            if !shown.contains(&line) {
                shown.push(line);
            }
        }
        shown
    }

    fn listed_by_owner(&self) -> Vec<(Type, &Type)> {
        let mut by_owner: Vec<&ReachingRead> = self.0.iter().collect();
        by_owner.sort_by_key(|reached| reached.owner);
        let mut listed: Vec<(Type, &Type)> = Vec::new();
        for reached in by_owner {
            let entry = (
                Type::Named(reached.owner, reached.arguments.clone()),
                &reached.read.read,
            );
            if !listed.contains(&entry) {
                listed.push(entry);
            }
        }
        listed
    }

    pub(in crate::types) fn into_reads(self) -> Vec<ReachingRead> {
        self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::typed_fixtures::TypedSource;
    use crate::types::fields::{FieldRead, ReadKind};
    use crate::types::ty::TypeVar;

    const OWNER: &str = "(defstruct sign :label i64)";

    fn unknown_read(program: &TypedProgram, var: usize) -> ReachingRead {
        ReachingRead {
            owner: program.entry_module().structs[0],
            arguments: Vec::new(),
            read: FieldRead {
                read: Type::Var(TypeVar::new(var)),
                kind: ReadKind::Value,
            },
        }
    }

    #[test]
    fn reads_that_print_alike_list_their_owner_once() {
        let program = TypedSource::expand(OWNER).typed();
        let reads =
            ReachingReadSet::new(vec![unknown_read(&program, 0), unknown_read(&program, 1)]);

        assert_eq!(reads.shown(&program).len(), 1);
    }
}
