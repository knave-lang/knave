use std::rc::Rc;

use rustc_hash::FxHashSet;

use super::{DeclaredByMacro, Definer, KeptForm};
use crate::core::{Declaration, DefinitionForm, Keyword, ModuleId, QualifiedName};
use crate::expand::ExpansionTables;
use crate::expand::budget_arena::BudgetId;
use crate::expand::form_records::attached_subjects::AttachedSubjects;
use crate::expand::form_records::reach_record::{
    Attachment, ClaimedNames, Defined, GivenFields, GivenNames, WrittenNames,
};
use crate::expand::form_records::written_symbols::WrittenSymbols;
use crate::reader::{Form, Symbol};

pub(in crate::expand) struct KeptNames<'t> {
    tables: &'t ExpansionTables,
    subjects: AttachedSubjects<'t>,
}

pub(in crate::expand) struct Given {
    pub(in crate::expand) writer: BudgetId,
    pub(in crate::expand) names: Defined<'static>,
    pub(in crate::expand) attachment: Attachment,
}

impl<'t> KeptNames<'t> {
    pub(in crate::expand) fn new(tables: &'t ExpansionTables, module: ModuleId) -> Self {
        Self {
            tables,
            subjects: AttachedSubjects::new(tables, module),
        }
    }

    pub(in crate::expand) fn given_by(&self, kept: &KeptForm) -> Given {
        let claimed = self.claimed(kept);
        let attachment = self.attachment(kept, &claimed);
        let names = GivenNames {
            claimed,
            fields: Self::fields(kept),
            cases: self.cases(kept),
        };
        Given {
            writer: kept.writer,
            names: Defined::NamesOf(names),
            attachment,
        }
    }

    fn attachment(&self, kept: &KeptForm, claimed: &ClaimedNames) -> Attachment {
        match claimed {
            ClaimedNames::Known(_) => Attachment::Named(Vec::new()),
            ClaimedNames::Guessed(_) => {
                Attachment::FailedCall(self.subjects.types_written_in(&kept.form))
            }
        }
    }

    fn claimed(&self, kept: &KeptForm) -> ClaimedNames {
        match &kept.definer {
            Definer::Macro(_, declared) if !declared.is_empty() => {
                ClaimedNames::Known(WrittenNames::default())
            }
            Definer::Kernel(DefinitionForm::Def) => {
                ClaimedNames::Known(WrittenNames::first_of(&kept.form))
            }
            Definer::Kernel(_) => ClaimedNames::Known(WrittenNames::of(&kept.form)),
            Definer::Macro(..) | Definer::FailedMacro => {
                ClaimedNames::Guessed(self.guessed(&kept.form))
            }
        }
    }

    fn guessed(&self, call: &Form) -> Vec<Rc<str>> {
        let parts = call.as_list().and_then(<[Form]>::split_first);
        let arguments = parts.map_or(&[][..], |(_, arguments)| arguments);
        let written = WrittenSymbols::anywhere_in(arguments);
        let written = written.into_iter().map(Symbol::name);
        let written: FxHashSet<&str> = written
            .map(|name| Keyword::field_name(name).unwrap_or(name))
            .collect();
        let methods = self.methods_of_traits_in(&written);
        written.into_iter().map(Rc::from).chain(methods).collect()
    }

    fn methods_of_traits_in(&self, written: &FxHashSet<&str>) -> Vec<Rc<str>> {
        let bindings = &self.tables.bindings;
        let traits = self.tables.trait_methods.iter();
        let named = traits.filter(|(owner, _)| written.contains(bindings.get(**owner).name()));
        let methods = named.flat_map(|(_, of)| &of.methods);
        methods
            .map(|(method, _)| bindings.get(*method).name().into())
            .collect()
    }

    fn fields(kept: &KeptForm) -> GivenFields {
        let may_declare_fields = match &kept.definer {
            Definer::Kernel(_) => false,
            Definer::Macro(_, declared) => {
                declared.is_empty() || declared.iter().any(DeclaredByMacro::is_type)
            }
            Definer::FailedMacro => true,
        };
        if may_declare_fields {
            GivenFields::AtLeast(WrittenNames::of(&kept.form).into_keywords())
        } else {
            GivenFields::None
        }
    }

    fn cases(&self, kept: &KeptForm) -> Vec<Rc<str>> {
        match &kept.definer {
            Definer::Kernel(DefinitionForm::Enum) => {
                WrittenNames::after_the_name_in(&kept.form).into_plain()
            }
            Definer::Macro(definer, declared) if declared.is_empty() => {
                if self.tables.bindings.is_saved(*definer) {
                    return Vec::new();
                }
                WrittenNames::of(&kept.form).into_plain()
            }
            Definer::Macro(_, declared) => {
                declared.iter().filter_map(DeclaredByMacro::case).collect()
            }
            Definer::FailedMacro => WrittenNames::of(&kept.form).into_plain(),
            Definer::Kernel(_) => Vec::new(),
        }
    }
}

impl DeclaredByMacro {
    fn is_type(&self) -> bool {
        self.declaration == Declaration::Type
    }

    fn case(&self) -> Option<Rc<str>> {
        let case = QualifiedName::new(&self.name).last_segment()?;
        (self.declaration == Declaration::Value).then(|| case.into())
    }
}
