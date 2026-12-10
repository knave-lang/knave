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
    mode: Option<ReferenceKind>,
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
            mode: own_mode.or(inherited),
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
        if !matches!(variant.payload, super::enums::VariantPayload::None) {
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
        let ty = Self::binding_mode_type(value.matched, value.mode);
        self.locals.bind(binding, ty.clone());
        TypedPatternKind::Bind(TypedBinder::new(binding, ty, span))
    }

    fn named_variant_pattern(
        &mut self,
        named: NamedPattern<'_>,
        value: MatchedValue<'_>,
    ) -> Result<TypedPatternKind, Diagnostic> {
        let info = self.variant_candidates().variant_info(named.binding);
        let arguments = self.match_arguments(value.matched, info.owner, named.span)?;
        let target = VariantTarget::new(named.binding, info, arguments);
        let placement = PatternPlacement::new(named.written, named.span);
        self.variant_target_pattern(target, placement, value.mode)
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
        let mode = value.mode;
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
        self.variant_target_pattern(target, placement, value.mode)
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
            let payloads = VariantPayloads::new(self.tables.declarations.types());
            let inferred = payloads.is_inferred_box(boxed);
            let payload = payloads.seen_by_pattern(boxed, storage.clone());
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

    fn binding_mode_type(matched: Type, mode: Option<ReferenceKind>) -> Type {
        match mode {
            Some(ReferenceKind::Shared) => Type::shared(matched),
            Some(ReferenceKind::Mutable) => Type::mutable(matched),
            None => matched,
        }
    }

    fn variant_candidates(&mut self) -> VariantCandidates<'_> {
        VariantCandidates::new(self.tables, self.unifier)
    }

    fn fresh_arguments(&mut self, owner: BindingId) -> Vec<Type> {
        self.tables.collected.fresh_arguments(owner, self.unifier)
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
