use std::rc::Rc;

use super::{DeclaredByMacro, Definer, KeptForm};
use crate::core::{BindingArena, Declaration, DefinitionForm, QualifiedName};
use crate::expand::budget_arena::BudgetId;
use crate::expand::form_records::reach_record::{Defined, GivenFields, GivenNames, WrittenNames};

pub(in crate::expand) struct KeptNames<'t> {
    bindings: &'t BindingArena,
}

pub(in crate::expand) struct Given {
    pub(in crate::expand) writer: BudgetId,
    pub(in crate::expand) names: Defined<'static>,
}

impl<'t> KeptNames<'t> {
    pub(in crate::expand) fn new(bindings: &'t BindingArena) -> Self {
        Self { bindings }
    }

    pub(in crate::expand) fn given_by(&self, kept: &KeptForm) -> Given {
        let names = GivenNames {
            written: Self::written(kept),
            fields: Self::fields(kept),
            cases: self.cases(kept),
        };
        let given = if kept.is_import() {
            Defined::NamesOfImport(names)
        } else {
            Defined::NamesOf(names)
        };
        Given {
            writer: kept.writer,
            names: given,
        }
    }

    fn written(kept: &KeptForm) -> WrittenNames {
        match &kept.definer {
            Definer::Macro(_, declared) if !declared.is_empty() => WrittenNames::default(),
            Definer::Kernel(DefinitionForm::Def) => WrittenNames::first_of(&kept.form),
            _ => WrittenNames::of(&kept.form),
        }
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
                if self.bindings.is_saved(*definer) {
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
