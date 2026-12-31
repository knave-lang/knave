use crate::source::Span;
use crate::types::declarations::EnumTable;
use crate::types::ty::Type;
use crate::types::unification::Unifier;

pub(in crate::types) struct EntrySuccess<'a> {
    unifier: &'a mut Unifier,
    enums: &'a EnumTable,
}

impl<'a> EntrySuccess<'a> {
    pub(in crate::types) fn new(unifier: &'a mut Unifier, enums: &'a EnumTable) -> Self {
        Self { unifier, enums }
    }

    pub(in crate::types) fn settle(&mut self, entry: &Type, span: Span) {
        if let Some(success) = self.open_result_success(entry) {
            self.unifier.unify(&success, &Type::unit(), span).ok();
        }
    }

    fn open_result_success(&self, function: &Type) -> Option<Type> {
        let Type::Function(_, _, result) = self.unifier.resolve(function) else {
            return None;
        };
        let Type::Named(binding, arguments) = *result else {
            return None;
        };
        let [success, _] = arguments.as_slice() else {
            return None;
        };
        let success = self.unifier.shallow(success);
        let open = matches!(success, Type::Var(var) if self.unifier.bounds(var).is_empty());
        (open && self.enums.get(binding)?.is_result_shaped()).then_some(success)
    }
}
