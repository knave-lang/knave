use super::signature_links::{ElidedLifetimes, Signature};
use crate::types::{SyntheticScheme, SyntheticTemplate, TemplateRead, Type};

pub struct CompilerSignature {
    parameters: Vec<Type>,
    result: Type,
    read: TemplateRead,
}

impl CompilerSignature {
    pub fn of(template: &str, function: &Type) -> Option<Self> {
        let template = SyntheticTemplate::named(template)?;
        let (parameters, result) = SyntheticScheme::of(template, function)?.into_parts();
        Some(Self {
            parameters,
            result,
            read: template.read(),
        })
    }

    pub fn signature(&self) -> Signature<'_> {
        Signature {
            parameters: self.parameters.iter().collect(),
            result: &self.result,
            elided: ElidedLifetimes::MatchByDepth,
        }
    }

    pub fn leaves_out(&self, position: usize) -> bool {
        position > 0 && self.read.lends_only_its_collection()
    }
}

#[cfg(test)]
mod tests {
    use super::CompilerSignature;
    use crate::core::BindingId;
    use crate::ownership::lambda_source::LambdaSource;
    use crate::ownership::loan_slots::type_slots::TypeSlots;
    use crate::ownership::loan_slots::{SignatureLinks, Slot, SlotStep};
    use crate::types::{ClosureKind, SyntheticTemplate, Type};

    struct LookupFixture {
        source: LambdaSource,
    }

    impl LookupFixture {
        const MAP: BindingId = BindingId::from_index(0);
        const OPTION: BindingId = BindingId::from_index(1);
        const KEY: SlotStep = SlotStep::Argument(0);
        const VALUE: SlotStep = SlotStep::Argument(1);

        fn new() -> Self {
            Self {
                source: LambdaSource::new("(defn main ())"),
            }
        }

        fn borrow() -> Type {
            Type::shared(Type::unit())
        }

        fn map() -> Type {
            Type::Named(Self::MAP, vec![Self::borrow(), Self::borrow()])
        }

        fn option(held: Type) -> Type {
            Type::Named(Self::OPTION, vec![held])
        }

        fn known(
            template: &SyntheticTemplate,
            parameters: Vec<Type>,
            result: Type,
        ) -> CompilerSignature {
            let function = Type::Function(ClosureKind::Fn, parameters, Box::new(result));
            CompilerSignature::of(template.text(), &function)
                .expect("the compiler knows this template")
        }

        fn carried(
            &self,
            template: &SyntheticTemplate,
            (parameters, result): (Vec<Type>, Type),
            steps: &[SlotStep],
        ) -> Vec<Slot> {
            let known = Self::known(template, parameters, result);
            SignatureLinks::new(&known.signature(), TypeSlots::new(self.source.program()))
                .parameter_links(0)
                .carry(Self::slot(steps))
                .collect()
        }

        fn slot(steps: &[SlotStep]) -> Slot {
            steps.iter().fold(Slot::TOP, |slot, step| slot.step(*step))
        }
    }

    #[test]
    fn a_lookup_keeps_a_value_s_borrow_at_and_behind_the_borrow_it_returns() {
        let fixture = LookupFixture::new();
        let types = || {
            (
                vec![Type::shared(LookupFixture::map())],
                LookupFixture::option(Type::shared(LookupFixture::borrow())),
            )
        };
        let read = |part| {
            let held = [SlotStep::Referent, part];
            fixture.carried(&SyntheticTemplate::LOOK_UP, types(), &held)
        };
        let returned = LookupFixture::slot(&[SlotStep::Argument(0)]);
        assert_eq!(read(LookupFixture::KEY), [returned]);
        assert_eq!(
            read(LookupFixture::VALUE),
            [returned, returned.step(SlotStep::Referent)]
        );
    }

    #[test]
    fn a_key_read_from_a_map_keeps_a_value_s_borrow_out_of_the_key() {
        let fixture = LookupFixture::new();
        let read = |part| {
            let lent = Type::shared(LookupFixture::borrow());
            let types = (
                vec![Type::shared(LookupFixture::map())],
                LookupFixture::option(lent),
            );
            fixture.carried(&SyntheticTemplate::KEYS, types, &[SlotStep::Referent, part])
        };
        let item = LookupFixture::slot(&[SlotStep::Argument(0)]);
        assert_eq!(
            read(LookupFixture::KEY),
            [item, item.step(SlotStep::Referent)]
        );
        assert_eq!(read(LookupFixture::VALUE), [item]);
    }

    #[test]
    fn an_entry_iterated_out_of_a_map_keeps_each_borrow_on_its_side() {
        let fixture = LookupFixture::new();
        let sides = [LookupFixture::KEY, LookupFixture::VALUE];
        for (part, other) in sides.into_iter().zip(sides.into_iter().rev()) {
            let side = || Type::shared(LookupFixture::borrow());
            let types = (
                vec![Type::shared(LookupFixture::map())],
                LookupFixture::option(Type::Named(LookupFixture::MAP, vec![side(), side()])),
            );
            let entry = LookupFixture::slot(&[SlotStep::Argument(0)]);
            let carried = fixture.carried(
                &SyntheticTemplate::ITERATE,
                types,
                &[SlotStep::Referent, part],
            );
            assert!(carried.contains(&entry.step(part).step(SlotStep::Referent)));
            assert!(!carried.contains(&entry.step(other).step(SlotStep::Referent)));
        }
    }

    #[test]
    fn an_item_iterated_out_of_a_vector_keeps_its_borrow_at_and_behind_the_lent_one() {
        let fixture = LookupFixture::new();
        let item = SlotStep::Argument(0);
        let types = (
            vec![Type::shared(LookupFixture::option(LookupFixture::borrow()))],
            LookupFixture::option(Type::shared(LookupFixture::borrow())),
        );
        assert_eq!(
            fixture.carried(
                &SyntheticTemplate::ITERATE,
                types,
                &[SlotStep::Referent, item]
            ),
            [
                LookupFixture::slot(&[item]),
                LookupFixture::slot(&[item, SlotStep::Referent])
            ]
        );
    }

    #[test]
    fn an_item_copied_out_of_a_vector_keeps_only_its_own_borrow() {
        let fixture = LookupFixture::new();
        let item = SlotStep::Argument(0);
        let carried = |steps: &[SlotStep]| {
            let types = (
                vec![Type::shared(LookupFixture::option(LookupFixture::borrow()))],
                LookupFixture::option(LookupFixture::borrow()),
            );
            fixture.carried(&SyntheticTemplate::ITERATE_COPIED, types, steps)
        };
        assert_eq!(carried(&[]), []);
        assert_eq!(
            carried(&[SlotStep::Referent, item]),
            [LookupFixture::slot(&[item])]
        );
    }

    #[test]
    fn an_updated_map_keeps_each_borrow_where_it_was() {
        let fixture = LookupFixture::new();
        for part in [LookupFixture::KEY, LookupFixture::VALUE] {
            let types = (vec![LookupFixture::map()], LookupFixture::map());
            assert_eq!(
                fixture.carried(&SyntheticTemplate::MAP_UPDATE, types, &[part]),
                [LookupFixture::slot(&[part])]
            );
        }
    }

    #[test]
    fn a_value_copied_out_of_an_option_leaves_the_borrow_it_was_behind() {
        let fixture = LookupFixture::new();
        let carried = |steps: &[SlotStep]| {
            let lent = Type::shared(LookupFixture::borrow());
            let types = (
                vec![LookupFixture::option(lent)],
                LookupFixture::option(LookupFixture::borrow()),
            );
            fixture.carried(&SyntheticTemplate::COPY_OUT_OF_OPTION, types, steps)
        };
        let copied = SlotStep::Argument(0);
        assert_eq!(carried(&[copied]), []);
        assert_eq!(
            carried(&[copied, SlotStep::Referent]),
            [LookupFixture::slot(&[copied])]
        );
    }

    #[test]
    fn a_template_the_program_writes_has_no_compiler_signature() {
        let function = Type::Function(
            ClosureKind::Fn,
            vec![LookupFixture::map()],
            Box::new(LookupFixture::map()),
        );
        assert!(CompilerSignature::of("{0}", &function).is_none());
    }

    #[test]
    fn a_template_that_reads_nothing_has_no_compiler_signature() {
        let function = Type::Function(
            ClosureKind::Fn,
            vec![Type::shared(LookupFixture::map())],
            Box::new(LookupFixture::option(LookupFixture::borrow())),
        );
        let signature =
            |template: &SyntheticTemplate| CompilerSignature::of(template.text(), &function);
        assert!(signature(&SyntheticTemplate::VALUES).is_some());
        assert!(signature(&SyntheticTemplate::PUSH).is_none());
    }

    #[test]
    fn only_a_lookup_leaves_out_what_follows_its_collection() {
        let map = LookupFixture::map();
        let lookup = LookupFixture::known(
            &SyntheticTemplate::LOOK_UP,
            vec![Type::shared(map.clone())],
            LookupFixture::option(LookupFixture::borrow()),
        );
        let update = LookupFixture::known(&SyntheticTemplate::MAP_UPDATE, vec![map.clone()], map);
        assert_eq!(
            [0, 1].map(|position| lookup.leaves_out(position)),
            [false, true]
        );
        assert!(!update.leaves_out(1));
    }
}
