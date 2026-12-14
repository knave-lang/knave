use super::enums::VariantPayload;
use super::expectation::Expectation;
use super::forms::{LiteralUnknowns, LiteralValue};
use super::locals::Locals;
use super::passing::PassingTables;
use super::peeling::ReferencePeeling;
use super::short_pattern::ShortPattern;
use super::ty::Type;
use super::typed::{TypedBinder, TypedPattern, TypedPatternKind};
use super::unification::Unification;
use super::unifier::{LiteralKind, Unifier};
use super::variant_arm_reference::VariantArmReference;
use super::variant_candidates::VariantCandidates;
use super::variant_payloads::VariantPayloads;
use super::variant_target::VariantTarget;
use super::{BoxedPayload, PayloadPosition};
use super::{pattern_fields::PatternFields, pattern_placement::PatternPlacement};
use crate::core::{
    BindingId, BindingKind, Literal, Pattern, PatternArguments, PatternKind, PrimitiveType,
    ReferenceKind,
};
use crate::diagnostic::Diagnostic;
use crate::source::Span;

pub(super) struct PatternTyping<'a> {
    tables: PassingTables<'a>,
    unifier: &'a mut Unifier,
    locals: &'a mut Locals,
}

struct MatchedValue<'e> {
    expected: &'e Type,
    matched: Type,
    own_mode: Option<ReferenceKind>,
    inherited: Option<ReferenceKind>,
}

impl MatchedValue<'_> {
    fn mode(&self) -> Option<ReferenceKind> {
        self.own_mode.or(self.inherited)
    }

    fn binder_type(self, resolved_position: Type) -> Type {
        let borrowed_position = Self::binding_mode_type(resolved_position.clone(), self.inherited);
        // Argument passing collapses only shared layers, so a binder behind a
        // mutable layer keeps one layer fewer, which rustc's deref coercion accepts.
        match borrowed_position.innermost_referent() {
            Type::Mut(_, _) => self.binder_type_through_mutable(resolved_position),
            _ => borrowed_position,
        }
    }

    fn binder_type_through_mutable(self, resolved_position: Type) -> Type {
        match self.own_mode {
            Some(_) => resolved_position,
            None => Self::binding_mode_type(self.matched, self.inherited),
        }
    }

    fn binding_mode_type(matched: Type, mode: Option<ReferenceKind>) -> Type {
        match mode {
            Some(ReferenceKind::Shared) => Type::shared(matched),
            Some(ReferenceKind::Mutable) => Type::mutable(matched),
            None => matched,
        }
    }
}

struct BareNamePattern<'a, 'e> {
    binding: BindingId,
    name: &'a str,
    candidates: &'a [BindingId],
    outer: Option<BindingId>,
    value: MatchedValue<'e>,
    span: Span,
}

struct NamedPattern<'a> {
    binding: BindingId,
    written: &'a PatternArguments,
    span: Span,
}

struct PayloadPatterns<'a> {
    owner: BindingId,
    variant: usize,
    patterns: Vec<&'a Pattern>,
    storage: Vec<Type>,
}

impl<'a> PatternTyping<'a> {
    pub(super) fn new(
        tables: PassingTables<'a>,
        unifier: &'a mut Unifier,
        locals: &'a mut Locals,
    ) -> Self {
        Self {
            tables,
            unifier,
            locals,
        }
    }

    pub(super) fn lower_pattern(
        &mut self,
        pattern: &Pattern,
        expected: &Type,
        inherited: Option<ReferenceKind>,
    ) -> Result<TypedPattern, Diagnostic> {
        let (matched, own_mode) = ReferencePeeling::new(self.unifier).peel(expected);
        let value = MatchedValue {
            expected,
            matched,
            own_mode,
            inherited,
        };
        let kind = match &pattern.kind {
            PatternKind::Wildcard => Ok(TypedPatternKind::Wildcard),
            PatternKind::Bind(binding) => Ok(self.bind_pattern(*binding, value, pattern.span)),
            PatternKind::BareName {
                name,
                binding,
                candidates,
                outer,
            } => self.bare_name_pattern(BareNamePattern {
                binding: *binding,
                name,
                candidates,
                outer: *outer,
                value,
                span: pattern.span,
            }),
            PatternKind::Variant(binding, written) => {
                let named = NamedPattern {
                    binding: *binding,
                    written,
                    span: pattern.span,
                };
                self.named_variant_pattern(named, value)
            }
            PatternKind::Struct(binding, written) => {
                let named = NamedPattern {
                    binding: *binding,
                    written,
                    span: pattern.span,
                };
                self.struct_pattern(named, value)
            }
            PatternKind::ShortVariant {
                name,
                candidates,
                arguments,
            } => {
                let short = ShortPattern {
                    name,
                    candidates,
                    written: arguments,
                    span: pattern.span,
                };
                self.short_variant_pattern(&short, value)
            }
            PatternKind::Literal(literal) => self.literal_pattern(literal, &value, pattern.span),
        };
        kind.map(|kind| TypedPattern {
            kind,
            boxed: false,
            span: pattern.span,
        })
    }

    fn bare_name_pattern(
        &mut self,
        pattern: BareNamePattern<'_, '_>,
    ) -> Result<TypedPatternKind, Diagnostic> {
        match self.nullary_variant(&pattern)? {
            Some(variant) => {
                self.locals.mark_variant_arm(
                    pattern.binding,
                    VariantArmReference {
                        outer: pattern.outer,
                        variant,
                    },
                );
                Ok(TypedPatternKind::Variant(variant, Vec::new()))
            }
            None => Ok(self.bind_pattern(pattern.binding, pattern.value, pattern.span)),
        }
    }

    fn nullary_variant(
        &mut self,
        pattern: &BareNamePattern<'_, '_>,
    ) -> Result<Option<BindingId>, Diagnostic> {
        let BareNamePattern {
            name,
            candidates,
            value,
            span,
            ..
        } = pattern;
        let matched = &value.matched;
        if let Type::Named(owner, _) = self.unifier.shallow(matched)
            && self.tables.declarations.types().enums.get(owner).is_some()
        {
            return Ok(self.find_nullary_variant(owner, name, candidates));
        }
        if !matches!(self.unifier.shallow(matched), Type::Var(_)) {
            return Ok(None);
        }
        let variants = self.variant_candidates();
        let owner = variants
            .variant_info(variants.unique_candidate(candidates, *span)?)
            .owner;
        let arguments = self.fresh_arguments(owner);
        let expected = Type::Named(owner, arguments);
        self.unification()
            .expect(Expectation::plain(&expected), matched, *span)?;
        Ok(self.find_nullary_variant(owner, name, candidates))
    }

    fn find_nullary_variant(
        &self,
        owner: BindingId,
        name: &str,
        candidates: &[BindingId],
    ) -> Option<BindingId> {
        let definition = self.tables.declarations.types().enums.get(owner)?;
        let variant = definition
            .variants
            .iter()
            .find(|variant| variant.name.as_ref() == name)?;
        if !matches!(variant.payload, VariantPayload::None) {
            return None;
        }
        candidates.iter().copied().find(|binding| {
            matches!(
                self.tables.bindings.get(*binding).kind(),
                BindingKind::Variant(_, info) if info.owner == owner
            )
        })
    }

    fn literal_pattern(
        &mut self,
        literal: &Literal,
        value: &MatchedValue<'_>,
        span: Span,
    ) -> Result<TypedPatternKind, Diagnostic> {
        let literal_type = LiteralValue::new(literal, span).literal_type(self);
        let matched = self.unifier.resolve(&value.matched);
        if matches!(literal, Literal::String(_)) && Self::is_string_position(&matched) {
            return Ok(TypedPatternKind::Literal(literal.clone(), matched));
        }
        let compared = match literal {
            Literal::String(_) => value.expected,
            _ => &matched,
        };
        self.unification()
            .expect(Expectation::plain(compared), &literal_type, span)?;
        Ok(TypedPatternKind::Literal(
            literal.clone(),
            self.unifier.resolve(&literal_type),
        ))
    }

    fn is_string_position(ty: &Type) -> bool {
        matches!(
            ty,
            Type::Primitive(PrimitiveType::String | PrimitiveType::Str)
        )
    }

    fn bind_pattern(
        &mut self,
        binding: BindingId,
        value: MatchedValue<'_>,
        span: Span,
    ) -> TypedPatternKind {
        let resolved_position = self.unifier.resolve(value.expected);
        let ty = value.binder_type(resolved_position);
        self.locals.bind(binding, ty.clone());
        TypedPatternKind::Bind(TypedBinder::new(binding, ty, span))
    }

    fn named_variant_pattern(
        &mut self,
        named: NamedPattern<'_>,
        value: MatchedValue<'_>,
    ) -> Result<TypedPatternKind, Diagnostic> {
        let mode = value.mode();
        let info = self.variant_candidates().variant_info(named.binding);
        let arguments = self.match_arguments(value.matched, info.owner, named.span)?;
        let target = VariantTarget::new(named.binding, info, arguments);
        let placement = PatternPlacement::new(named.written, named.span);
        self.variant_target_pattern(target, placement, mode)
    }

    fn variant_target_pattern(
        &mut self,
        target: VariantTarget,
        placement: PatternPlacement<'_>,
        mode: Option<ReferenceKind>,
    ) -> Result<TypedPatternKind, Diagnostic> {
        let VariantTarget { binding, info, .. } = target;
        let variant_name = self.variant_candidates().variant_name(binding).to_owned();
        let shape = self.tables.declarations.types().enums.variant_shape(info);
        let storage = shape.storage(&target.arguments, self.unifier);
        let placed = placement.place(&variant_name, &shape.pattern_fields())?;
        drop(shape);
        let payloads = PayloadPatterns {
            owner: info.owner,
            variant: info.index,
            patterns: placed,
            storage,
        };
        let typed = self.lower_payload_patterns(payloads, mode)?;
        Ok(TypedPatternKind::Variant(binding, typed))
    }

    fn struct_pattern(
        &mut self,
        named: NamedPattern<'_>,
        value: MatchedValue<'_>,
    ) -> Result<TypedPatternKind, Diagnostic> {
        let NamedPattern {
            binding,
            written,
            span,
        } = named;
        let mode = value.mode();
        let arguments = self.match_arguments(value.matched, binding, span)?;
        let fields = self
            .tables
            .declarations
            .types()
            .structs
            .get(binding)
            .map(|definition| definition.instantiated_fields(&arguments))
            .unwrap_or_default();
        let names = fields.iter().map(|(name, _)| name.as_ref()).collect();
        let placement = PatternPlacement::new(written, span);
        let placed = placement.place(
            self.tables.bindings.get(binding).name(),
            &PatternFields::Named(names),
        )?;
        let typed = placed
            .into_iter()
            .zip(&fields)
            .map(|(pattern, (_, field_type))| self.lower_pattern(pattern, field_type, mode))
            .collect::<Result<Vec<_>, Diagnostic>>()?;
        Ok(TypedPatternKind::Struct(binding, typed))
    }

    fn short_variant_pattern(
        &mut self,
        short: &ShortPattern<'_>,
        value: MatchedValue<'_>,
    ) -> Result<TypedPatternKind, Diagnostic> {
        let target = self
            .variant_candidates()
            .short_pattern_target(short, &value.matched)?;
        let placement = PatternPlacement::new(short.written, short.span);
        self.variant_target_pattern(target, placement, value.mode())
    }

    fn lower_payload_patterns(
        &mut self,
        payloads: PayloadPatterns<'_>,
        mode: Option<ReferenceKind>,
    ) -> Result<Vec<TypedPattern>, Diagnostic> {
        let PayloadPatterns {
            owner,
            variant,
            patterns,
            storage,
        } = payloads;
        let mut typed = Vec::with_capacity(patterns.len());
        for (payload, (pattern, storage)) in patterns.iter().zip(&storage).enumerate() {
            let boxed = BoxedPayload::at(owner, PayloadPosition { variant, payload });
            let variant_payloads = VariantPayloads::new(self.tables.declarations.types());
            let inferred = variant_payloads.is_inferred_box(boxed);
            let payload = variant_payloads.seen_by_pattern(boxed, storage.clone());
            let mut value = self.lower_pattern(pattern, &payload, mode)?;
            value.boxed = inferred;
            typed.push(value);
        }
        Ok(typed)
    }

    fn match_arguments(
        &mut self,
        matched: Type,
        owner: BindingId,
        span: Span,
    ) -> Result<Vec<Type>, Diagnostic> {
        match self.unifier.shallow(&matched) {
            Type::Named(binding, arguments) if binding == owner => Ok(arguments),
            Type::Var(_) => {
                let arguments = self.fresh_arguments(owner);
                let named = Type::Named(owner, arguments.clone());
                self.unification()
                    .expect(Expectation::plain(&named), &matched, span)?;
                Ok(arguments)
            }
            found => {
                let expected = Type::Named(owner, self.fresh_arguments(owner));
                self.unification()
                    .expect(Expectation::plain(&expected), &found, span)?;
                Ok(Vec::new())
            }
        }
    }

    fn variant_candidates(&mut self) -> VariantCandidates<'_> {
        VariantCandidates::new(self.tables, self.unifier)
    }

    fn fresh_arguments(&mut self, owner: BindingId) -> Vec<Type> {
        (self.tables.collected.type_arities).fresh_arguments(owner, self.unifier)
    }

    fn unification(&mut self) -> Unification<'_> {
        self.tables.unification(self.unifier)
    }
}

impl LiteralUnknowns for PatternTyping<'_> {
    fn fresh_literal(&mut self, kind: LiteralKind) -> Type {
        self.unifier.fresh_literal(kind)
    }
}

#[cfg(test)]
mod tests {
    use super::super::locals::Locals;
    use super::super::passing::PassingFixture;
    use super::super::ty::Type;
    use super::super::typed::{TypedPattern, TypedPatternKind};
    use crate::core::{
        BindingId, Literal, Pattern, PatternArguments, PatternKind, PatternPart, ReferenceKind,
    };
    use crate::diagnostic::Diagnostic;
    use crate::reader::{Number, NumberValue};

    struct PatternTypingFixture {
        passing: PassingFixture,
        locals: Locals,
    }

    impl PatternTypingFixture {
        const SOURCE: &'static str = "
            (defenum light red green (dimmed int))
            (defn main () 0)";

        fn new() -> Self {
            Self {
                passing: PassingFixture::of_source(Self::SOURCE),
                locals: Locals::default(),
            }
        }

        fn lower(&mut self, kind: PatternKind, expected: &Type) -> TypedPattern {
            self.try_lower(kind, expected)
                .unwrap_or_else(|_| panic!("the pattern fits its position"))
        }

        fn try_lower(
            &mut self,
            kind: PatternKind,
            expected: &Type,
        ) -> Result<TypedPattern, Diagnostic> {
            self.lower_inheriting(kind, expected, None)
        }

        fn lower_inheriting(
            &mut self,
            kind: PatternKind,
            expected: &Type,
            inherited: Option<ReferenceKind>,
        ) -> Result<TypedPattern, Diagnostic> {
            let pattern = Pattern::new(kind, PassingFixture::span());
            self.passing
                .pattern_typing(&mut self.locals)
                .lower_pattern(&pattern, expected, inherited)
        }

        fn binder_type_under_shared(&mut self, expected: &Type) -> Type {
            let binder = self.binder();
            let shared = Some(ReferenceKind::Shared);
            self.lower_inheriting(PatternKind::Bind(binder), expected, shared)
                .unwrap_or_else(|_| panic!("a binder fits any position"));
            self.locals.type_of(binder)
        }

        fn payload_binder_type(&mut self, expected: &Type) -> Type {
            let binder = self.binder();
            self.lower(self.dimmed(PatternKind::Bind(binder)), expected);
            self.locals.type_of(binder)
        }

        fn dimmed(&self, payload: PatternKind) -> PatternKind {
            let payload = Pattern::new(payload, PassingFixture::span());
            let arguments = PatternArguments {
                parts: vec![PatternPart::Positional(payload)],
            };
            PatternKind::Variant(self.passing.binding("light/dimmed"), arguments)
        }

        fn literal_type(&mut self, kind: PatternKind, expected: &Type) -> Type {
            let TypedPatternKind::Literal(_, literal_type) = self.lower(kind, expected).kind else {
                panic!("a literal pattern lowers to a literal")
            };
            literal_type
        }

        fn open_type(&mut self) -> Type {
            self.passing.unifier().fresh()
        }

        fn resolved(&mut self, ty: &Type) -> Type {
            self.passing.unifier().resolve(ty)
        }

        fn light(&self) -> Type {
            Type::Named(self.passing.binding("light"), Vec::new())
        }

        fn bare_name(&self, name: &str) -> PatternKind {
            PatternKind::BareName {
                name: name.into(),
                binding: self.binder(),
                candidates: vec![self.passing.binding(&format!("light/{name}"))],
                outer: None,
            }
        }

        fn binder(&self) -> BindingId {
            self.passing.binding("main")
        }

        fn number() -> PatternKind {
            PatternKind::Literal(Literal::Number(Number::new("7", NumberValue::Integer(7))))
        }

        fn text() -> PatternKind {
            PatternKind::Literal(Literal::String("red".into()))
        }
    }

    #[test]
    fn a_number_pattern_takes_the_type_of_its_position() {
        let mut fixture = PatternTypingFixture::new();
        let literal_type =
            fixture.literal_type(PatternTypingFixture::number(), &PassingFixture::int());
        assert_eq!(literal_type, PassingFixture::int());
    }

    #[test]
    fn a_number_pattern_does_not_fit_a_string_position() {
        let mut fixture = PatternTypingFixture::new();
        let lowered = fixture.try_lower(PatternTypingFixture::number(), &PassingFixture::string());
        assert!(lowered.is_err());
    }

    #[test]
    fn a_text_pattern_under_a_borrowed_str_matches_the_str() {
        let mut fixture = PatternTypingFixture::new();
        let literal_type = fixture.literal_type(PatternTypingFixture::text(), &Type::str_ref());
        assert_eq!(literal_type, PassingFixture::str());
    }

    #[test]
    fn a_text_pattern_under_a_borrowed_open_value_makes_the_value_str() {
        let mut fixture = PatternTypingFixture::new();
        let open = fixture.open_type();
        fixture.lower(PatternTypingFixture::text(), &Type::shared(open.clone()));
        assert_eq!(fixture.resolved(&open), PassingFixture::str());
    }

    #[test]
    fn a_binder_under_its_own_mut_reference_keeps_mut_over_an_inherited_shared() {
        let mut fixture = PatternTypingFixture::new();
        let mutable = Type::mutable(PassingFixture::int());
        assert_eq!(fixture.binder_type_under_shared(&mutable), mutable);
    }

    #[test]
    fn a_binder_of_a_value_under_an_inherited_shared_takes_one_shared_layer() {
        let mut fixture = PatternTypingFixture::new();
        let borrowed = Type::shared(PassingFixture::int());
        assert_eq!(
            fixture.binder_type_under_shared(&PassingFixture::int()),
            borrowed
        );
    }

    #[test]
    fn a_binder_under_an_inherited_shared_borrows_its_reference_to_a_reference() {
        let mut fixture = PatternTypingFixture::new();
        let twice_borrowed = Type::shared(Type::str_ref());
        assert_eq!(
            fixture.binder_type_under_shared(&twice_borrowed),
            Type::shared(twice_borrowed)
        );
    }

    #[test]
    fn a_payload_binder_under_a_borrowed_case_takes_a_shared_layer() {
        let mut fixture = PatternTypingFixture::new();
        let borrowed_light = Type::shared(fixture.light());
        assert_eq!(
            fixture.payload_binder_type(&borrowed_light),
            Type::shared(PassingFixture::int())
        );
    }

    #[test]
    fn a_case_name_on_an_open_value_makes_the_value_its_enum() {
        let mut fixture = PatternTypingFixture::new();
        let open = fixture.open_type();
        let red = fixture.bare_name("red");
        fixture.lower(red, &open);
        assert_eq!(fixture.resolved(&open), fixture.light());
    }
}
