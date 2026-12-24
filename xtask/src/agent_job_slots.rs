use std::collections::BTreeSet;
use std::fs;

use yaml_rust2::{Yaml, YamlLoader};

use crate::workspace::WorkspaceFixture;

struct AgentJobSlots {
    workflows: Vec<(&'static str, String)>,
    choice: String,
    gate: String,
    watch: String,
    free_slot: String,
}

impl AgentJobSlots {
    const WORKFLOWS: [&str; 4] = [
        "crap-forecast.yml",
        "heavy-tests.yml",
        "pr-mutants.yml",
        "pr-mutants-shard.yml",
    ];
    const GATE_GROUP: &str = "agent-job-gate";

    fn read() -> Self {
        Self {
            workflows: Self::WORKFLOWS
                .map(|name| (name, Self::workflow(name)))
                .into(),
            choice: Self::workflow(AgentJob::CHOICE_WORKFLOW),
            gate: Self::workflow("agent-job-gate.yml"),
            watch: Self::workflow("agent-job-slot-watch.yml"),
            free_slot: Self::workflow("agent-job-free-slot.yml"),
        }
    }

    fn workflow(name: &str) -> String {
        let path = WorkspaceFixture::repository_root()
            .join(".github/workflows")
            .join(name);
        fs::read_to_string(&path)
            .unwrap_or_else(|error| panic!("cannot read {}: {error}", path.display()))
    }

    fn with_workflow_edit(mut self, name: &str, old: &str, new: &str) -> Self {
        let (_, workflow) = self
            .workflows
            .iter_mut()
            .find(|(workflow, _)| *workflow == name)
            .expect("the workflow holds agent jobs");
        *workflow = Self::edited(workflow, old, new);
        self
    }

    fn with_choice_edit(mut self, old: &str, new: &str) -> Self {
        self.choice = Self::edited(&self.choice, old, new);
        self
    }

    fn with_gate_edit(mut self, old: &str, new: &str) -> Self {
        self.gate = Self::edited(&self.gate, old, new);
        self
    }

    fn with_watch_edit(mut self, old: &str, new: &str) -> Self {
        self.watch = Self::edited(&self.watch, old, new);
        self
    }

    fn with_free_slot_edit(mut self, old: &str, new: &str) -> Self {
        self.free_slot = Self::edited(&self.free_slot, old, new);
        self
    }

    fn edited(text: &str, old: &str, new: &str) -> String {
        assert!(text.contains(old), "nothing to edit: `{old}`");
        text.replacen(old, new, 1)
    }

    fn faults(&self) -> Vec<String> {
        let mut faults: Vec<String> = self
            .workflows
            .iter()
            .flat_map(|(name, workflow)| Self::workflow_faults(name, workflow))
            .collect();
        faults.extend(self.gate_faults());
        faults.extend(self.watch_faults());
        faults
    }

    fn workflow_faults(name: &str, workflow: &str) -> Vec<String> {
        let jobs = AgentJob::all_of(name, &Self::parsed(workflow));
        let choices: BTreeSet<&str> = jobs
            .iter()
            .filter(|job| job.chooses_a_slot())
            .map(|job| job.key.as_str())
            .collect();
        jobs.iter().flat_map(|job| job.faults(&choices)).collect()
    }

    fn gate_faults(&self) -> Vec<String> {
        [
            ("choose", &self.choice, "the choice"),
            ("choose-again", &self.choice, "the second choice"),
            ("hold", &self.gate, "the closed gate"),
        ]
        .into_iter()
        .filter(|(job, workflow, _)| !Self::queues_in(workflow, job, Self::GATE_GROUP))
        .map(|(_, _, holder)| format!("{holder} does not queue at `{}`", Self::GATE_GROUP))
        .collect()
    }

    fn watch_faults(&self) -> Vec<String> {
        let mut faults: Vec<String> = [
            ("other-slots", "agent-job-slot-${{ matrix.slot }}"),
            ("last-slot", "agent-job-slot-${{ inputs.last-slot }}"),
        ]
        .into_iter()
        .filter(|(job, group)| !Self::queues_in(&self.watch, job, group))
        .map(|(job, group)| format!("the watch's `{job}` does not queue at `{group}`"))
        .collect();
        if !self.a_free_slot_cancels_the_closed_gate() {
            faults.push("a free slot does not cancel the closed gate".to_string());
        }
        faults
    }

    fn queues_in(workflow: &str, job: &str, group: &str) -> bool {
        let concurrency = &Self::parsed(workflow)["jobs"][job]["concurrency"];
        concurrency["group"].as_str() == Some(group)
            && concurrency["queue"].as_str() == Some(AgentJob::WHOLE_QUEUE)
    }

    fn a_free_slot_cancels_the_closed_gate(&self) -> bool {
        let closed_gate = &Self::parsed(&self.watch)["jobs"]["closed-gate"]["concurrency"];
        let open_gate = &Self::parsed(&self.free_slot)["jobs"]["open-gate"]["concurrency"];
        closed_gate["group"].as_str().is_some()
            && closed_gate["group"] == open_gate["group"]
            && open_gate["cancel-in-progress"].as_bool() == Some(true)
    }

    fn parsed(workflow: &str) -> Yaml {
        YamlLoader::load_from_str(workflow)
            .expect("the workflow is YAML")
            .remove(0)
    }
}

struct AgentJob {
    workflow: String,
    key: String,
    called_workflow: String,
    needs: Vec<String>,
    group: String,
    queue: String,
}

impl AgentJob {
    const CHOICE_WORKFLOW: &str = "agent-job-slot.yml";
    const SHARD_WORKFLOW: &str = "pr-mutants-shard.yml";
    const LOCAL_WORKFLOWS: &str = "./.github/workflows/";
    const TURN: &str = "agent-job-turn";
    const WHOLE_QUEUE: &str = "max";
    const GROUP_OPENING: &str = "agent-job-slot-${{ needs.";
    const GROUP_CLOSING: &str = ".outputs.slot }}";

    fn all_of(workflow_name: &str, workflow: &Yaml) -> Vec<Self> {
        workflow["jobs"]
            .as_hash()
            .expect("the workflow has jobs")
            .iter()
            .map(|(key, job)| Self::read(workflow_name, key, job))
            .collect()
    }

    fn read(workflow_name: &str, key: &Yaml, job: &Yaml) -> Self {
        let text = |value: &Yaml| value.as_str().unwrap_or_default().to_string();
        Self {
            workflow: workflow_name.to_string(),
            key: text(key),
            called_workflow: text(&job["uses"]).replace(Self::LOCAL_WORKFLOWS, ""),
            needs: job["needs"].as_vec().map_or_else(
                || vec![text(&job["needs"])],
                |needs| needs.iter().map(text).collect(),
            ),
            group: text(&job["concurrency"]["group"]),
            queue: text(&job["concurrency"]["queue"]),
        }
    }

    fn chooses_a_slot(&self) -> bool {
        self.called_workflow == Self::CHOICE_WORKFLOW
    }

    fn faults(&self, choices: &BTreeSet<&str>) -> Vec<String> {
        if self.called_workflow == Self::SHARD_WORKFLOW {
            return Vec::new();
        }
        let mut faults = Vec::new();
        if self.chooses_a_slot() {
            if self.group != Self::TURN {
                faults.push(self.fault("does not queue at `agent-job-turn`"));
            }
        } else if !self.takes_a_chosen_slot(choices) {
            faults.push(self.fault("takes no slot that `agent-job-slot.yml` chose for it"));
        }
        if self.queue != Self::WHOLE_QUEUE {
            faults.push(self.fault("has no `queue: max`"));
        }
        faults
    }

    fn takes_a_chosen_slot(&self, choices: &BTreeSet<&str>) -> bool {
        self.group
            .strip_prefix(Self::GROUP_OPENING)
            .and_then(|group| group.strip_suffix(Self::GROUP_CLOSING))
            .is_some_and(|choice| {
                choices.contains(choice) && self.needs.iter().any(|need| need == choice)
            })
    }

    fn fault(&self, problem: &str) -> String {
        format!("`{} {}` {problem}", self.workflow, self.key)
    }
}

#[test]
fn every_agent_job_takes_a_chosen_slot() {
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
            "`pr-mutants.yml extra` takes no slot that `agent-job-slot.yml` chose for it",
            "`pr-mutants.yml extra` has no `queue: max`"
        ]
    );
}

#[test]
fn a_chosen_slot_under_another_prefix_is_a_fault() {
    let slots = AgentJobSlots::read().with_workflow_edit(
        "pr-mutants-shard.yml",
        "agent-job-slot-${{",
        "mutant-slot-${{",
    );
    assert_eq!(
        slots.faults(),
        ["`pr-mutants-shard.yml test` takes no slot that `agent-job-slot.yml` chose for it"]
    );
}

#[test]
fn a_slot_of_a_job_that_chooses_none_is_a_fault() {
    let slots = AgentJobSlots::read().with_workflow_edit(
        "pr-mutants.yml",
        "needs.report-slot.outputs.slot }}",
        "needs.plan.outputs.slot }}",
    );
    assert_eq!(
        slots.faults(),
        ["`pr-mutants.yml report` takes no slot that `agent-job-slot.yml` chose for it"]
    );
}

#[test]
fn a_slot_of_a_choice_that_the_job_does_not_need_is_a_fault() {
    let slots = AgentJobSlots::read().with_workflow_edit(
        "pr-mutants.yml",
        "needs: [plan, report-slot]",
        "needs: plan",
    );
    assert_eq!(
        slots.faults(),
        ["`pr-mutants.yml report` takes no slot that `agent-job-slot.yml` chose for it"]
    );
}

#[test]
fn a_choice_outside_the_turn_is_a_fault() {
    let slots = AgentJobSlots::read().with_workflow_edit(
        "heavy-tests.yml",
        "group: agent-job-turn",
        "group: heavy-tests-turn",
    );
    assert_eq!(
        slots.faults(),
        ["`heavy-tests.yml slot` does not queue at `agent-job-turn`"]
    );
}

#[test]
fn a_group_without_queue_max_is_a_fault() {
    let slots =
        AgentJobSlots::read().with_workflow_edit("heavy-tests.yml", "      queue: max\n", "");
    assert_eq!(
        slots.faults(),
        ["`heavy-tests.yml slot` has no `queue: max`"]
    );
}

#[test]
fn a_choice_outside_the_gate_is_a_fault() {
    let slots = AgentJobSlots::read().with_choice_edit("agent-job-gate", "another-gate");
    assert_eq!(
        slots.faults(),
        ["the choice does not queue at `agent-job-gate`"]
    );
}

#[test]
fn a_closed_gate_that_replaces_the_waiting_choice_is_a_fault() {
    let slots = AgentJobSlots::read().with_gate_edit("queue: max", "queue: single");
    assert_eq!(
        slots.faults(),
        ["the closed gate does not queue at `agent-job-gate`"]
    );
}

#[test]
fn a_watch_that_leaves_the_queue_of_a_slot_is_a_fault() {
    let slots = AgentJobSlots::read().with_watch_edit("queue: max", "queue: single");
    assert_eq!(
        slots.faults(),
        ["the watch's `other-slots` does not queue at `agent-job-slot-${{ matrix.slot }}`"]
    );
}

#[test]
fn a_watch_of_another_last_slot_group_is_a_fault() {
    let slots = AgentJobSlots::read().with_watch_edit(
        "agent-job-slot-${{ inputs.last-slot }}",
        "last-slot-${{ inputs.last-slot }}",
    );
    assert_eq!(
        slots.faults(),
        ["the watch's `last-slot` does not queue at `agent-job-slot-${{ inputs.last-slot }}`"]
    );
}

#[test]
fn a_free_slot_that_cancels_another_group_is_a_fault() {
    let slots = AgentJobSlots::read().with_free_slot_edit("closed-gate", "open-gate");
    assert_eq!(
        slots.faults(),
        ["a free slot does not cancel the closed gate"]
    );
}

#[test]
fn a_free_slot_that_waits_for_the_closed_gate_is_a_fault() {
    let slots = AgentJobSlots::read()
        .with_free_slot_edit("cancel-in-progress: true", "cancel-in-progress: false");
    assert_eq!(
        slots.faults(),
        ["a free slot does not cancel the closed gate"]
    );
}
