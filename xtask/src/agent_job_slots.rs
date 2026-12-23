use std::collections::BTreeSet;
use std::fs;

use yaml_rust2::{Yaml, YamlLoader};

use crate::workspace::WorkspaceFixture;

struct AgentJobSlots {
    workflows: Vec<(&'static str, String)>,
    plan_script: String,
}

impl AgentJobSlots {
    const WORKFLOWS: [&str; 3] = ["crap-forecast.yml", "heavy-tests.yml", "pr-mutants.yml"];
    const SLOT_COUNT: &str = "readonly AGENT_JOB_SLOTS=";

    fn read() -> Self {
        Self {
            workflows: Self::WORKFLOWS
                .map(|name| (name, Self::contents(&format!("workflows/{name}"))))
                .into(),
            plan_script: Self::contents("mutation/plan-manifest.sh"),
        }
    }

    fn contents(path: &str) -> String {
        let path = WorkspaceFixture::repository_root()
            .join(".github")
            .join(path);
        fs::read_to_string(&path)
            .unwrap_or_else(|error| panic!("cannot read {}: {error}", path.display()))
    }

    fn with_workflow_edit(mut self, name: &str, old: &str, new: &str) -> Self {
        let (_, workflow) = self
            .workflows
            .iter_mut()
            .find(|(workflow, _)| *workflow == name)
            .expect("the workflow is one of the three");
        *workflow = Self::edited(workflow, old, new);
        self
    }

    fn with_plan_script_edit(mut self, old: &str, new: &str) -> Self {
        self.plan_script = Self::edited(&self.plan_script, old, new);
        self
    }

    fn edited(text: &str, old: &str, new: &str) -> String {
        assert!(text.contains(old), "nothing to edit: `{old}`");
        text.replacen(old, new, 1)
    }

    fn faults(&self) -> Vec<String> {
        let jobs = self.jobs();
        let mut faults: Vec<String> = jobs.iter().flat_map(AgentJob::faults).collect();
        let chains: BTreeSet<&str> = jobs.iter().filter_map(AgentJob::slot_chain).collect();
        if chains.len() != 1 {
            faults.push(format!(
                "the workflows hold {} different slot chains, not 1",
                chains.len()
            ));
        }
        faults.extend(
            chains
                .into_iter()
                .filter_map(|chain| self.slot_count_fault(chain)),
        );
        faults
    }

    fn jobs(&self) -> Vec<AgentJob> {
        self.workflows
            .iter()
            .flat_map(|(name, workflow)| AgentJob::all_of(name, workflow))
            .collect()
    }

    fn slot_count_fault(&self, chain: &str) -> Option<String> {
        let named: BTreeSet<String> = chain
            .split(" || ")
            .map(|choice| choice.rsplit(" && ").next().unwrap_or(choice))
            .map(|slot| slot.trim_matches('\'').to_string())
            .collect();
        let planned: BTreeSet<String> = (0..self.slot_count())
            .map(|slot| slot.to_string())
            .collect();
        (named != planned).then(|| {
            format!("the slot chain names {named:?}, but `AGENT_JOB_SLOTS` gives {planned:?}")
        })
    }

    fn slot_count(&self) -> usize {
        self.plan_script
            .lines()
            .find_map(|line| line.strip_prefix(Self::SLOT_COUNT))
            .and_then(|count| count.parse().ok())
            .expect("the plan script states `AGENT_JOB_SLOTS`")
    }
}

struct AgentJob {
    name: String,
    group: String,
    queue: String,
}

impl AgentJob {
    const GROUP_OPENING: &str = "agent-job-slot-${{ ";
    const GROUP_CLOSING: &str = " }}";
    const CHAIN_OPENING: &str = "endsWith(github.run_number, ";
    const PLANNED_SLOT_OPENING: &str = "fromJSON(needs.plan.outputs.slots)[";
    const PLANNED_SLOT_CLOSING: &str = "]";

    fn all_of(workflow_name: &str, workflow: &str) -> Vec<Self> {
        let documents = YamlLoader::load_from_str(workflow).expect("the workflow is YAML");
        documents[0]["jobs"]
            .as_hash()
            .expect("the workflow has jobs")
            .iter()
            .map(|(name, job)| Self::read(workflow_name, name, &job["concurrency"]))
            .collect()
    }

    fn read(workflow_name: &str, name: &Yaml, concurrency: &Yaml) -> Self {
        let text = |value: &Yaml| value.as_str().unwrap_or_default().to_string();
        Self {
            name: format!("{workflow_name} {}", text(name)),
            group: text(&concurrency["group"]),
            queue: text(&concurrency["queue"]),
        }
    }

    fn faults(&self) -> Vec<String> {
        let mut faults = Vec::new();
        if self.slot_chain().is_none() && !self.takes_a_planned_slot() {
            faults.push(format!("`{}` has no `agent-job-slot` group", self.name));
        }
        if self.queue != "max" {
            faults.push(format!("`{}` has no `queue: max`", self.name));
        }
        faults
    }

    fn slot_chain(&self) -> Option<&str> {
        self.slot_expression()
            .filter(|expression| expression.starts_with(Self::CHAIN_OPENING))
    }

    fn takes_a_planned_slot(&self) -> bool {
        self.slot_expression().is_some_and(|expression| {
            expression.starts_with(Self::PLANNED_SLOT_OPENING)
                && expression.ends_with(Self::PLANNED_SLOT_CLOSING)
        })
    }

    fn slot_expression(&self) -> Option<&str> {
        self.group
            .strip_prefix(Self::GROUP_OPENING)?
            .strip_suffix(Self::GROUP_CLOSING)
    }
}

#[test]
fn every_agent_job_takes_one_of_the_shared_slots() {
    assert_eq!(AgentJobSlots::read().faults(), Vec::<String>::new());
}

#[test]
fn a_job_without_a_group_is_a_fault() {
    let slots = AgentJobSlots::read().with_workflow_edit(
        "pr-mutants.yml",
        "jobs:\n",
        "jobs:\n  extra:\n    runs-on: ubuntu-latest\n",
    );
    assert_eq!(
        slots.faults(),
        [
            "`pr-mutants.yml extra` has no `agent-job-slot` group",
            "`pr-mutants.yml extra` has no `queue: max`"
        ]
    );
}

#[test]
fn a_planned_slot_under_another_prefix_is_a_fault() {
    let slots = AgentJobSlots::read().with_workflow_edit(
        "pr-mutants.yml",
        "agent-job-slot-${{ fromJSON(needs.plan.outputs.slots)[matrix.shard]",
        "mutant-slot-${{ fromJSON(needs.plan.outputs.slots)[matrix.shard]",
    );
    assert_eq!(
        slots.faults(),
        ["`pr-mutants.yml mutants` has no `agent-job-slot` group"]
    );
}

#[test]
fn a_planned_slot_with_more_than_its_index_is_a_fault() {
    let slots = AgentJobSlots::read().with_workflow_edit(
        "pr-mutants.yml",
        "fromJSON(needs.plan.outputs.slots)[0]",
        "fromJSON(needs.plan.outputs.slots)[0] || 'report'",
    );
    assert_eq!(
        slots.faults(),
        ["`pr-mutants.yml report` has no `agent-job-slot` group"]
    );
}

#[test]
fn a_group_without_queue_max_is_a_fault() {
    let slots =
        AgentJobSlots::read().with_workflow_edit("heavy-tests.yml", "      queue: max\n", "");
    assert_eq!(
        slots.faults(),
        ["`heavy-tests.yml heavy-tests` has no `queue: max`"]
    );
}

#[test]
fn a_chain_that_differs_is_a_fault() {
    let slots = AgentJobSlots::read().with_workflow_edit(
        "crap-forecast.yml",
        "endsWith(github.run_number, '2')",
        "endsWith(github.run_id, '2')",
    );
    assert_eq!(
        slots.faults(),
        ["the workflows hold 2 different slot chains, not 1"]
    );
}

#[test]
fn a_changed_slot_count_is_a_fault() {
    let slots =
        AgentJobSlots::read().with_plan_script_edit("AGENT_JOB_SLOTS=10", "AGENT_JOB_SLOTS=2");
    let faults = slots.faults();
    assert_eq!(faults.len(), 1, "{faults:?}");
    assert!(
        faults[0].ends_with("but `AGENT_JOB_SLOTS` gives {\"0\", \"1\"}"),
        "{faults:?}"
    );
}
