use super::reaching_read::ReachingRead;
use super::reaching_read_set::ReachingReadSet;
use super::reaching_structs::{ReachedStruct, ReachingStructs};
use crate::types::fields::{FieldReader, OpenRead, ReadRefusal, WrittenRefusal};
use crate::types::instantiation::InstantiationReport;
use crate::types::traits::CopyRules;
use crate::types::ty::Type;
use crate::types::typed::TypedProgram;

pub(in crate::types) struct ReachingReads<'r> {
    report: &'r InstantiationReport,
    program: &'r TypedProgram,
}

impl<'r> ReachingReads<'r> {
    pub(in crate::types) fn new(
        report: &'r InstantiationReport,
        program: &'r TypedProgram,
    ) -> Self {
        Self { report, program }
    }

    pub(in crate::types) fn of(
        &self,
        reader: &FieldReader,
    ) -> Result<ReachingReadSet, WrittenRefusal> {
        let open_struct = WrittenRefusal::Read(ReadRefusal::OpenStruct);
        let structs = ReachingStructs::new(self.report)
            .of(reader.binding, reader.owner)
            .ok_or(open_struct)?;
        let mut arguments = structs.iter().flat_map(|(_, arguments)| arguments);
        if !arguments.all(Type::is_concrete) {
            return Err(open_struct);
        }
        Ok(self.reads_in(structs, reader))
    }

    pub(in crate::types) fn when_passed(&self, reader: &FieldReader) -> ReachingReadSet {
        let structs = ReachingStructs::new(self.report).passed_to(reader.binding, reader.owner);
        self.reads_in(structs, reader)
    }

    fn reads_in(&self, structs: Vec<ReachedStruct>, reader: &FieldReader) -> ReachingReadSet {
        let declarations = &self.program.declarations;
        let reads = OpenRead::new(CopyRules::new(declarations, &self.program.generics));
        let mut found = Vec::new();
        for (owner, arguments) in structs {
            let definition = declarations.types().structs.get(owner);
            let read =
                definition.and_then(|known| reads.through_bound(known, &reader.field, &arguments));
            if let Some(read) = read {
                found.push(ReachingRead {
                    owner,
                    arguments,
                    read,
                });
            }
        }
        ReachingReadSet::new(found)
    }
}
