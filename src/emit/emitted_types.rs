use rustc_hash::FxHashSet;

use super::unsized_parameters::UnsizedParameters;
use crate::core::BindingId;
use crate::types::{
    BoxedPayload, EnumTable, GenericId, RustTypeTable, StructTable, TypeDeclarations,
};

#[derive(Clone, Copy)]
pub struct EmittedTypes<'a> {
    declared: &'a TypeDeclarations,
    unsized_parameters: &'a UnsizedParameters,
    destroyed: &'a FxHashSet<BindingId>,
}

impl<'a> EmittedTypes<'a> {
    pub fn new(
        declared: &'a TypeDeclarations,
        unsized_parameters: &'a UnsizedParameters,
        destroyed: &'a FxHashSet<BindingId>,
    ) -> Self {
        Self {
            declared,
            unsized_parameters,
            destroyed,
        }
    }

    pub fn destroyed(&self) -> &'a FxHashSet<BindingId> {
        self.destroyed
    }

    pub fn structs(&self) -> &'a StructTable {
        self.declared.structs()
    }

    pub fn enums(&self) -> &'a EnumTable {
        self.declared.enums()
    }

    pub fn rust_types(&self) -> &'a RustTypeTable {
        self.declared.rust_types()
    }

    pub fn boxes(&self, payload: &BoxedPayload) -> bool {
        self.declared.boxes(payload)
    }

    pub fn is_unsized(&self, generic: GenericId) -> bool {
        self.unsized_parameters.contains(generic)
    }
}

#[cfg(test)]
mod tests {
    use rustc_hash::FxHashSet;

    use super::EmittedTypes;
    use crate::emit::plan::EmitPlan;
    use crate::emit::unsized_parameters::UnsizedParameters;
    use crate::ownership::OwnershipChecker;
    use crate::typed_fixtures::TypedSource;
    use crate::types::{
        BoxedPayload, DefinitionTable, GenericId, InstantiationReport, PayloadPosition, Type,
        TypedProgram,
    };

    struct MeasureFixture {
        program: TypedProgram,
    }

    impl MeasureFixture {
        const MEASURE: &str = "
            (use kernel enum)
            (def first-slice
              (rust \"{0}.as_slice()\"
                (where (a) (fn ((ref (vec a))) (ref (slice a))))))
            (defn measure (value) (len value))
            (enum chain end (link u32 chain))";
        const SLICE_CALL: &str = "
            (defn main ()
              (local numbers (vec 1 2 3))
              (println (measure (first-slice numbers))))";
        const VECTOR_CALL: &str = "
            (defn main ()
              (local numbers (vec 1 2 3))
              (println (measure (ref numbers))))";
        const LINK: usize = 1;
        const LINK_NUMBER: usize = 0;
        const LINK_REST: usize = 1;

        fn calling(main: &str) -> Self {
            let source = format!("{}\n{main}", Self::MEASURE);
            let mut program = TypedSource::expand(&source).typed();
            let verdict = OwnershipChecker::check(&mut program, &InstantiationReport::default());
            assert!(!verdict.is_refused(), "the fixture checks");
            Self { program }
        }

        fn measured_generic(&self) -> GenericId {
            let definition = self
                .program
                .modules
                .iter()
                .flat_map(|module| &module.definitions)
                .find(|definition| {
                    self.program.bindings.get(definition.binding).name() == "measure"
                })
                .expect("the fixture defines measure");
            let Type::Function(_, parameters, _) = &definition.scheme.body else {
                panic!("measure is a function");
            };
            match parameters[0].referent() {
                Type::Generic(generic) => *generic,
                other => panic!("measure takes a generic, not {other:?}"),
            }
        }

        fn emitted_boxes(&self, payload: usize) -> bool {
            let chain = self
                .program
                .bindings
                .ids()
                .find(|binding| self.program.bindings.get(*binding).name() == "chain")
                .expect("the fixture declares chain");
            let link = PayloadPosition {
                variant: Self::LINK,
                payload,
            };
            let plan = self.plan();
            let unsized_parameters = UnsizedParameters::of(&self.program, &plan);
            EmittedTypes::new(
                self.program.declarations.types(),
                &unsized_parameters,
                &FxHashSet::default(),
            )
            .boxes(&BoxedPayload::at(chain, link))
        }

        fn plan(&self) -> EmitPlan<'_> {
            let definitions = DefinitionTable::of(&self.program);
            EmitPlan::build(&self.program, &self.program.ownership.reach, definitions)
                .unwrap_or_else(|_| panic!("the fixture plans"))
        }

        fn measured_generic_is_unsized(&self) -> bool {
            let plan = self.plan();
            let unsized_parameters = UnsizedParameters::of(&self.program, &plan);
            EmittedTypes::new(
                self.program.declarations.types(),
                &unsized_parameters,
                &FxHashSet::default(),
            )
            .is_unsized(self.measured_generic())
        }
    }

    #[test]
    fn a_generic_instantiated_with_a_slice_is_unsized() {
        let fixture = MeasureFixture::calling(MeasureFixture::SLICE_CALL);
        assert!(fixture.measured_generic_is_unsized());
    }

    #[test]
    fn a_generic_instantiated_with_a_vector_reference_stays_sized() {
        let fixture = MeasureFixture::calling(MeasureFixture::VECTOR_CALL);
        assert!(!fixture.measured_generic_is_unsized());
    }

    #[test]
    fn a_recursive_payload_is_emitted_boxed() {
        let fixture = MeasureFixture::calling(MeasureFixture::VECTOR_CALL);
        assert!(fixture.emitted_boxes(MeasureFixture::LINK_REST));
    }

    #[test]
    fn a_plain_payload_is_emitted_unboxed() {
        let fixture = MeasureFixture::calling(MeasureFixture::VECTOR_CALL);
        assert!(!fixture.emitted_boxes(MeasureFixture::LINK_NUMBER));
    }
}
