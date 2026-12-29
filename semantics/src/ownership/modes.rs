use rustc_hash::{FxHashMap, FxHashSet};

use super::callers::Callers;
use super::copied_parameters::CopiedParameters;
use super::functions::{FunctionInfo, FunctionTable, ParamMode, ParamSlot};
use super::inferred_modes::InferredModes;
use super::owned_next_values::OwnedNextValues;
use super::usage::{Usage, UsageCollector};
use super::value_kinds::ValueKind;
use super::worklist::Worklist;
use crate::core::BindingId;
use crate::source::Span;
use crate::types::{CopyRules, TailCalls, TailRecurrence, TypedBinder, TypedLambda};

pub struct ModeInference<'a> {
    functions: &'a FunctionTable,
    copy: CopyRules<'a>,
    copied: &'a CopiedParameters,
}

impl<'a> ModeInference<'a> {
    pub fn new(
        functions: &'a FunctionTable,
        copy: CopyRules<'a>,
        copied: &'a CopiedParameters,
    ) -> Self {
        Self {
            functions,
            copy,
            copied,
        }
    }

    pub fn run(&self) -> InferredModes {
        let mut inferred = InferredModes::new(self.initial_modes());
        let mut callers = Callers::default();
        let mut pending = self.seed();
        while let Some(binding) = pending.pop() {
            let usage = self.usage(binding, inferred.modes());
            callers.record(binding, &usage.callees);
            let owned = self.owned_next_values(binding, inferred.modes());
            if inferred.raise(usage, self.copied) | inferred.own(owned) {
                pending.extend([binding]);
                pending.extend(callers.of_function(binding).iter().copied());
                pending.extend(callers.of_functions(self.copied.copies_of_function(binding)));
            }
        }
        inferred
    }

    pub fn owning_uses(
        &self,
        function: BindingId,
        modes: &FxHashMap<BindingId, ParamMode>,
    ) -> Vec<(BindingId, Span)> {
        self.usage(function, modes).owning_uses
    }

    pub fn closure_parameter_mode(
        &self,
        closure: &TypedLambda,
        parameter: &TypedBinder,
        modes: &FxHashMap<BindingId, ParamMode>,
    ) -> ParamMode {
        if let Some(written) = ParamMode::of_reference(&parameter.ty) {
            return written;
        }
        let kind = ValueKind::of(&parameter.ty, &self.copy);
        let tracked = FxHashMap::from_iter([(parameter.binding, kind)]);
        let usage = UsageCollector::new(self.functions, modes, &self.copy, tracked)
            .collect(&closure.body, TailRecurrence::default());
        (usage.required.get(&parameter.binding).copied()).unwrap_or(ParamMode::Copy)
    }

    fn seed(&self) -> Worklist {
        Worklist::of(self.functions.sorted_definition_bindings().into_iter())
    }

    fn initial_modes(&self) -> FxHashMap<BindingId, ParamMode> {
        let mut modes: FxHashMap<BindingId, ParamMode> = (self.functions.iter())
            .flat_map(|(binding, function)| self.function_modes(*binding, function))
            .collect();
        self.copied.share_reader_modes(&mut modes);
        modes
    }

    fn function_modes(
        &self,
        binding: BindingId,
        function: &FunctionInfo,
    ) -> Vec<(BindingId, ParamMode)> {
        let rebuilt =
            TailCalls::of(Some(binding), &function.lambda).rebuilt_parameters(&function.lambda);
        function
            .params
            .iter()
            .map(|slot| (slot.binding, self.initial_mode(slot, &rebuilt)))
            .collect()
    }

    fn initial_mode(&self, slot: &ParamSlot, rebuilt: &FxHashSet<BindingId>) -> ParamMode {
        if !slot.inferable {
            FunctionTable::fixed_mode(slot, &self.copy)
        } else {
            let rebuilt = rebuilt.contains(&slot.binding) && !slot.ty.is_held_as_view();
            ValueKind::of(&slot.ty, &self.copy).starting_mode(rebuilt)
        }
    }

    fn usage(&self, binding: BindingId, modes: &FxHashMap<BindingId, ParamMode>) -> Usage {
        let function = self
            .functions
            .definition(binding)
            .expect("the worklist holds definitions");
        let tracked = function
            .params
            .iter()
            .filter(|slot| slot.inferable && !slot.ty.is_held_as_view())
            .map(|slot| {
                let kind = ValueKind::of(&slot.ty, &self.copy);
                (slot.binding, kind.held_as(modes[&slot.binding]))
            })
            .collect();
        let next_values = self.next_value_modes(function, modes);
        let recurrence = TailRecurrence::of(binding, &function.lambda, next_values);
        UsageCollector::new(self.functions, modes, &self.copy, tracked)
            .collect(&function.lambda.body, recurrence)
    }

    fn owned_next_values(
        &self,
        binding: BindingId,
        modes: &FxHashMap<BindingId, ParamMode>,
    ) -> Vec<(BindingId, Span)> {
        (self.functions.definition(binding)).map_or_else(Vec::new, |function| {
            OwnedNextValues::new(&self.copy, modes).of(binding, function)
        })
    }

    fn next_value_modes(
        &self,
        function: &FunctionInfo,
        modes: &FxHashMap<BindingId, ParamMode>,
    ) -> Vec<ParamMode> {
        let parameters = function.params.iter();
        parameters
            .map(|slot| self.next_value_mode(slot, modes[&slot.binding]))
            .collect()
    }

    fn next_value_mode(&self, slot: &ParamSlot, mode: ParamMode) -> ParamMode {
        let written_through = mode == ParamMode::Mut
            && slot.inferable
            && ValueKind::of(&slot.ty, &self.copy) != ValueKind::Moving;
        if written_through {
            ParamMode::Copy
        } else {
            mode
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ModeInference;
    use crate::core::BindingId;
    use crate::ownership::copied_parameters::CopiedParameters;
    use crate::ownership::functions::FunctionTable;
    use crate::typed_fixtures::TypedSource;
    use crate::types::{CopyRules, TypedProgram};

    struct SeedFixture {
        program: TypedProgram,
        functions: FunctionTable,
    }

    impl SeedFixture {
        const RANGES: &str = "
            (defn leaf-range ((kilowatt-hours f64)) (* kilowatt-hours 6.5))
            (defn ariya-range ((kilowatt-hours f64)) (* kilowatt-hours 5.8))
            (defn sakura-range ((kilowatt-hours f64)) (* kilowatt-hours 6.9))
            (defn kona-range ((kilowatt-hours f64)) (* kilowatt-hours 6.2))
            (defn niro-range ((kilowatt-hours f64)) (* kilowatt-hours 5.9))
            (defn bolt-range ((kilowatt-hours f64)) (* kilowatt-hours 6.1))
            (defn zoe-range ((kilowatt-hours f64)) (* kilowatt-hours 7.1))
            (defn ioniq-range ((kilowatt-hours f64)) (* kilowatt-hours 6.4))
            (defn polestar-range ((kilowatt-hours f64)) (* kilowatt-hours 5.2))
            (defn taycan-range ((kilowatt-hours f64)) (* kilowatt-hours 4.8))
            (defn enyaq-range ((kilowatt-hours f64)) (* kilowatt-hours 5.5))
            (defn main ()
              (println (leaf-range 40.0) (ariya-range 63.0) (sakura-range 20.0))
              (println (kona-range 64.0) (niro-range 64.8) (bolt-range 65.0))
              (println (zoe-range 52.0) (ioniq-range 77.4) (polestar-range 78.0))
              (println (taycan-range 93.4) (enyaq-range 82.0)))";

        fn new() -> Self {
            let program = TypedSource::expand(Self::RANGES).typed();
            let functions = FunctionTable::collect(&program);
            Self { program, functions }
        }

        fn seeded_order(&self) -> Vec<BindingId> {
            let copy = CopyRules::new(&self.program.declarations, &self.program.generics);
            let mut seed =
                ModeInference::new(&self.functions, copy, &CopiedParameters::default()).seed();
            std::iter::from_fn(|| seed.pop()).collect()
        }
    }

    #[test]
    fn mode_inference_seeds_definitions_in_binding_order() {
        assert!(SeedFixture::new().seeded_order().is_sorted());
    }

    #[test]
    fn mode_inference_seeds_every_definition() {
        let fixture = SeedFixture::new();
        assert_eq!(
            fixture.seeded_order().len(),
            fixture.functions.definitions().count()
        );
    }
}
