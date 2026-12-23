use super::function_uses::FunctionUses;
use super::instantiation_target::InstantiationTarget;
use super::open_program::OpenProgram;
use super::pinning::InstantiationReport;
use super::ty::{GenericId, Type};
use super::use_kind::UseKind;
use super::use_site::UseSite;
use super::written_signatures::WrittenSignatures;
use super::{DefinitionGraph, TypedProgram, TypedSource};
use crate::core::{BindingId, ClosureKind, PrimitiveType};

pub(super) struct FunctionUsesFixture {
    source: TypedSource,
    typed: TypedProgram,
    report: InstantiationReport,
}

impl FunctionUsesFixture {
    const LITERAL_FUNCTION: &str = "(defn is-one (x) (= x 1))";

    pub(super) fn new() -> Self {
        let source = TypedSource::expand(Self::LITERAL_FUNCTION);
        let graph = DefinitionGraph::of(source.program());
        let typed = source.check(&graph);
        let report = InstantiationReport::of(source.program(), &graph, &typed);
        Self {
            source,
            typed,
            report,
        }
    }

    pub(super) fn open_program(&self) -> OpenProgram<'_> {
        OpenProgram::new(&self.report, &self.typed)
    }

    pub(super) fn literal(&self) -> GenericId {
        (self.typed.generics.keys().copied())
            .find(|generic| self.typed.literal_generics.kind_of(*generic).is_some())
            .expect("`x` is a literal")
    }

    pub(super) fn called_with(&self, passed: Type) -> FunctionUses {
        self.called_with_each([passed])
    }

    pub(super) fn called_with_each(&self, passed: impl IntoIterator<Item = Type>) -> FunctionUses {
        let calls = (passed.into_iter())
            .map(|passed| Self::call(passed, Type::Primitive(PrimitiveType::Bool)));
        self.used_at(calls.collect())
    }

    pub(super) fn called_as(&self, passed: Type, result: Type) -> FunctionUses {
        self.used_at(vec![Self::call(passed, result)])
    }

    fn call(passed: Type, result: Type) -> UseSite {
        UseSite {
            enclosing: BindingId::from_index(0),
            actual: Type::Function(ClosureKind::Fn, vec![passed], Box::new(result)),
            kind: UseKind::Call,
        }
    }

    fn used_at(&self, sites: Vec<UseSite>) -> FunctionUses {
        let mut uses = FunctionUses::new(self.target(), sites);
        uses.resolve(|site, target| target.types_given(&site.actual));
        uses
    }

    fn target(&self) -> InstantiationTarget {
        let written = WrittenSignatures::of(self.source.program());
        (InstantiationTarget::all_of(&self.typed, &written).into_values())
            .find(|target| target.literals().contains(self.literal()))
            .expect("the function takes a literal")
    }
}
