use rustc_hash::{FxHashMap, FxHashSet};

use super::scheme_bindings::SchemeBindings;
use super::ty::{GenericId, Type};
use super::typed::{TypedDefinition, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram};
use super::unborrowed::Unborrowed;
use super::written_refusal::WrittenRefusal;
use crate::core::BindingId;
use crate::diagnostic::Diagnostics;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) struct RefusedRead {
    pub(super) function: BindingId,
    pub(super) owner: GenericId,
    pub(super) field_trait: BindingId,
    pub(super) refusal: WrittenRefusal,
}

#[derive(Default)]
pub(super) struct InheritedRefusals {
    sources: Vec<RefusedRead>,
    held: Vec<(RefusedRead, Diagnostics)>,
}

impl InheritedRefusals {
    pub(super) fn record_source(&mut self, refused: RefusedRead) {
        self.sources.push(refused);
    }

    pub(super) fn hold(&mut self, refused: RefusedRead, refusals: Diagnostics) {
        self.held.push((refused, refusals));
    }

    pub(super) fn admitted(self, program: &TypedProgram) -> Diagnostics {
        let mut repeated = None;
        let mut admitted = Diagnostics::default();
        for (refused, refusals) in self.held {
            let repeated = repeated.get_or_insert_with(|| {
                RefusalReach::of(program).reached_from(self.sources.clone())
            });
            if !repeated.contains(&refused) {
                admitted.extend(refusals);
            }
        }
        admitted
    }
}

struct CallSite<'p> {
    caller: BindingId,
    callee: &'p TypedDefinition,
    instantiated: &'p Type,
}

struct CallSiteCollector<'p> {
    definitions: FxHashMap<BindingId, &'p TypedDefinition>,
    sites: Vec<CallSite<'p>>,
}

impl<'p> CallSiteCollector<'p> {
    fn collect(&mut self, expr: &'p TypedExpr, caller: BindingId) {
        if let TypedExprKind::Leaf(TypedLeaf::Global(callee)) = &expr.kind
            && let Some(callee) = self.definitions.get(callee)
        {
            self.sites.push(CallSite {
                caller,
                callee,
                instantiated: &expr.ty,
            });
        }
        for child in expr.children() {
            self.collect(child, caller);
        }
    }
}

struct RefusalReach<'p> {
    sites: Vec<CallSite<'p>>,
}

impl<'p> RefusalReach<'p> {
    fn of(program: &'p TypedProgram) -> Self {
        let definitions = (program.modules.iter()).flat_map(|module| &module.definitions);
        let mut collector = CallSiteCollector {
            definitions: definitions.map(|found| (found.binding, found)).collect(),
            sites: Vec::new(),
        };
        let callers: Vec<&TypedDefinition> = collector.definitions.values().copied().collect();
        for caller in callers {
            collector.collect(&caller.value, caller.binding);
        }
        Self {
            sites: collector.sites,
        }
    }

    fn reached_from(&self, mut pending: Vec<RefusedRead>) -> FxHashSet<RefusedRead> {
        let mut reached = FxHashSet::default();
        while let Some(refused) = pending.pop() {
            for (caller, owner) in self.passed_owners(refused) {
                let inherited = RefusedRead {
                    function: caller,
                    owner,
                    ..refused
                };
                if reached.insert(inherited) {
                    pending.push(inherited);
                }
            }
        }
        reached
    }

    fn passed_owners(&self, refused: RefusedRead) -> impl Iterator<Item = (BindingId, GenericId)> {
        let sites = self.sites.iter();
        let calls = sites.filter(move |site| site.callee.binding == refused.function);
        calls.filter_map(move |site| {
            let passed =
                SchemeBindings::new(site.callee).of_parameter(site.instantiated, refused.owner)?;
            match Unborrowed::of(&passed) {
                Type::Generic(owner) => Some((site.caller, *owner)),
                _ => None,
            }
        })
    }
}
