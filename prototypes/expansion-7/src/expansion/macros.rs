use super::Expansion;
use super::host::MacroHost;
use crate::interpret::Interpreter;
use crate::requests::{Current, EvaluatedGlobal, Handled, MacroApplication, ScopeChange};
use crate::syntax::{Diagnostic, Form};

struct MacroRun;

impl MacroRun {
    const DEPTH_LIMIT: usize = 64;

    fn run<'s>(name: &str, expansion: &mut Expansion<'s>) -> Result<Form, Diagnostic> {
        let Some(code) = expansion.macros.table.code(name) else {
            return Err(Diagnostic(format!("{name} has no macro code")));
        };
        let inner = Current.handle(expansion).one_macro_deeper();
        if inner.macro_depth > Self::DEPTH_LIMIT {
            return Err(Diagnostic(format!("{name} expands too deeply")));
        }
        inner.within(expansion, |expansion| {
            Interpreter::new(&mut MacroHost::new(expansion)).run(&code)
        })
    }
}

impl<'s> Handled<Expansion<'s>> for MacroApplication<'_> {
    fn handle(self, expansion: &mut Expansion<'s>) -> Result<Form, Diagnostic> {
        MacroRun::run(self.0.head().unwrap_or_default(), expansion)
    }
}

impl<'s> Handled<Expansion<'s>> for EvaluatedGlobal<'_> {
    fn handle(self, expansion: &mut Expansion<'s>) -> Result<Form, Diagnostic> {
        MacroRun::run(self.0, expansion)
    }
}
