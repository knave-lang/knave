use rustc_hash::FxHashMap;

use super::changing_readers::ChangingReaders;
use super::field_reader::FieldReader;
use crate::diagnostic::Diagnostic;
use crate::source::Span;
use crate::types::display::TypeDisplay;
use crate::types::lent_places::LentPlaces;
use crate::types::passing::PassedCall;
use crate::types::problems::{BorrowedFieldChange, BorrowedFieldProblems};
use crate::types::program_definitions::ProgramDefinitions;
use crate::types::scheme_match::SchemeMatch;
use crate::types::ty::Type;
use crate::types::typed::{TypedExpr, TypedProgram};
use crate::types::unborrowed::Unborrowed;

pub(in crate::types) struct BorrowedFieldChanges<'p> {
    program: &'p TypedProgram,
    changing: &'p ChangingReaders,
}

struct ChangedReader<'p> {
    reader: &'p FieldReader,
    scheme: &'p Type,
    change: Span,
}

impl<'p> BorrowedFieldChanges<'p> {
    pub(in crate::types) fn new(program: &'p TypedProgram, changing: &'p ChangingReaders) -> Self {
        Self { program, changing }
    }

    pub(in crate::types) fn refused(&self, reader: &'p FieldReader) -> Vec<Diagnostic> {
        let definitions = ProgramDefinitions::new(self.program);
        let (Some(change), Some(definition)) = (
            self.changing.change_by(reader),
            definitions.find(reader.binding),
        ) else {
            return Vec::new();
        };
        let changed = ChangedReader {
            reader,
            scheme: &definition.scheme.body,
            change,
        };
        (definitions.iter())
            .flat_map(|caller| self.refused_in(&caller.value, &changed))
            .collect()
    }

    fn refused_in(&self, expr: &TypedExpr, changed: &ChangedReader) -> Vec<Diagnostic> {
        if let Some(refused) = self.refused_use(expr, expr.span, changed) {
            return vec![refused];
        }
        let Some(PassedCall { callee, arguments }) = PassedCall::of(expr) else {
            return self.refused_in_all(expr.children(), changed);
        };
        let owner = Type::Generic(changed.reader.owner);
        let parameters = changed.scheme.parameters().unwrap_or_default();
        let passed = (parameters.iter()).position(|passed| Unborrowed::of(passed) == &owner);
        let site = passed.and_then(|position| arguments.get(position));
        let refused = site.and_then(|site| self.refused_use(callee, site.value.span, changed));
        let Some(refused) = refused else {
            return self.refused_in_all(expr.children(), changed);
        };
        let nested = arguments.iter().map(|argument| &argument.value).collect();
        let mut refusals = vec![refused];
        refusals.extend(self.refused_in_all(nested, changed));
        refusals
    }

    fn refused_in_all(&self, exprs: Vec<&TypedExpr>, changed: &ChangedReader) -> Vec<Diagnostic> {
        (exprs.into_iter())
            .flat_map(|expr| self.refused_in(expr, changed))
            .collect()
    }

    fn refused_use(
        &self,
        used: &TypedExpr,
        site: Span,
        changed: &ChangedReader,
    ) -> Option<Diagnostic> {
        let ChangedReader {
            reader,
            scheme,
            change,
        } = changed;
        let named = used.function_value()?;
        if named.binding != reader.binding {
            return None;
        }
        let mut bound = FxHashMap::default();
        SchemeMatch::bind(scheme, named.ty, &mut bound);
        let owner = Unborrowed::of(bound.get(&reader.owner)?);
        let stored = LentPlaces::new(self.program).declared_field(owner, &reader.field)?;
        let display = TypeDisplay::new(&self.program.bindings, &self.program.generics);
        let meets_the_bound =
            reader.inferred_at.is_inferred() || stored.referent() == reader.read.referent();
        (meets_the_bound && matches!(stored, Type::Ref(..))).then(|| {
            BorrowedFieldProblems::new(&reader.field, *change).changed(&BorrowedFieldChange {
                function: self.program.bindings.get(named.binding).name().to_string(),
                owner: display.show(owner),
                stored: display.show(&stored),
                site,
            })
        })
    }
}
