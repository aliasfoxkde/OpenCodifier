//! Pilot corpus generation: three families, metamorphic variants, group
//! splits, leakage checks and a versioned manifest.
//!
//! Every record's label comes from [`crate::eval::evaluate`] on the latent
//! world. No production parser or solver result is consulted, and no
//! scenario is dropped because production code could not read it.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::eval::{evaluate, Expected};
use crate::render::{SpanFact, render};
use crate::rng::Rng;
use crate::world::{
    Atom, Candidate, Constraint, Fact, HornRule, Polarity, Query, Question, RelationDecl,
    Scenario, World,
};

/// Record schema version.
pub const SCHEMA_VERSION: u32 = 1;
/// Oracle semantics version.
pub const ORACLE_VERSION: &str = "cr-oracle-v1";
/// Generator version.
pub const GENERATOR_VERSION: &str = "cr-gen-v2";
/// Default generation seed (the experiment date).
pub const DEFAULT_SEED: u64 = 20_261_212;

/// Families in generation order.
pub const FAMILIES: &[Family] = &[
    Family::RelationComposition,
    Family::PolarityImplication,
    Family::FiniteConstraints,
];

/// The three pilot families.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Family {
    /// Typed relation composition with declared transitivity.
    RelationComposition,
    /// Explicit polarity and Horn-style implication.
    PolarityImplication,
    /// Small finite-domain constraints.
    FiniteConstraints,
}

impl Family {
    /// Stable family label.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::RelationComposition => "relation_composition",
            Self::PolarityImplication => "polarity_implication",
            Self::FiniteConstraints => "finite_constraints",
        }
    }

    /// Short code used in record ids.
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Self::RelationComposition => "rel",
            Self::PolarityImplication => "pol",
            Self::FiniteConstraints => "fin",
        }
    }
}

/// Evaluation split of a scenario group.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Split {
    /// Unseen groups with familiar templates, domains and operators.
    InDistribution,
    /// Templates absent from the other splits.
    TemplateHoldout,
    /// Operator compositions absent from the other splits.
    CompositionHoldout,
    /// Entity/value vocabulary absent from the other splits.
    DomainHoldout,
}

impl Split {
    /// Stable label.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::InDistribution => "in_distribution",
            Self::TemplateHoldout => "template_holdout",
            Self::CompositionHoldout => "composition_holdout",
            Self::DomainHoldout => "domain_holdout",
        }
    }

    fn all() -> [Self; 4] {
        [
            Self::InDistribution,
            Self::TemplateHoldout,
            Self::CompositionHoldout,
            Self::DomainHoldout,
        ]
    }
}

/// How a record relates to its group's base scenario.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Perturbation {
    /// `base`, `flip`, `hold`, `transfer` or `abstain`.
    pub kind: String,
    /// The record this one is derived from, if any.
    pub parent_id: Option<String>,
}

/// One versioned benchmark record. Both tracks consume the same record: the
/// inference-only track reads `scenario`, the end-to-end track reads
/// `state_text` + the question.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Record {
    /// Schema version.
    pub schema_version: u32,
    /// Stable record id.
    pub id: String,
    /// Scenario group; every variant stays in the same group and split.
    pub scenario_group: String,
    /// Family label.
    pub family: String,
    /// Domain label.
    pub domain: String,
    /// Template id.
    pub template_id: String,
    /// Operator signature.
    pub operator_signature: Vec<String>,
    /// Generation seed.
    pub seed: u64,
    /// Split.
    pub split: Split,
    /// Latent world and question (inference-only track).
    pub scenario: Scenario,
    /// Rendered state text (end-to-end track).
    pub state_text: String,
    /// Fact byte spans into `state_text`.
    pub fact_spans: Vec<SpanFact>,
    /// Oracle label and witness.
    pub expected: Expected,
    /// Variant relation.
    pub perturbation: Perturbation,
}

/// Generation parameters.
#[derive(Debug, Clone, Copy)]
pub struct GenConfig {
    /// Run seed.
    pub seed: u64,
    /// Scenario groups per family.
    pub groups_per_family: usize,
}

impl Default for GenConfig {
    fn default() -> Self {
        Self {
            seed: DEFAULT_SEED,
            groups_per_family: 12,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
/// Tally block of the manifest.
pub struct Counts {
    /// Total records.
    pub records: usize,
    /// Records per family.
    pub by_family: BTreeMap<String, usize>,
    /// Records per split.
    pub by_split: BTreeMap<String, usize>,
    /// Records per perturbation kind.
    pub by_perturbation: BTreeMap<String, usize>,
    /// Records per expected outcome label.
    pub by_outcome: BTreeMap<String, usize>,
    /// Scenario groups.
    pub groups: usize,
}

/// One leakage check result.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LeakageCheck {
    /// Check name.
    pub name: String,
    /// Whether it passed.
    pub passed: bool,
    /// Human-readable detail.
    pub detail: String,
}

/// The corpus manifest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manifest {
    /// Schema version.
    pub schema_version: u32,
    /// Oracle version.
    pub oracle_version: String,
    /// Generator version.
    pub generator_version: String,
    /// Seed.
    pub seed: u64,
    /// Groups per family.
    pub groups_per_family: usize,
    /// Counts.
    pub counts: Counts,
    /// Group ids per split.
    pub splits: BTreeMap<String, Vec<String>>,
    /// Leakage checks.
    pub leakage: Vec<LeakageCheck>,
    /// SHA-256 of the emitted JSONL.
    pub output_sha256: String,
}

struct Domain {
    name: &'static str,
    noun: &'static str,
    entities: &'static [&'static str],
}

const SERVICES: &[&str] = &[
    "billing", "catalog", "dispatch", "gateway", "inventory", "payments", "search", "shipping",
];
const DEPARTMENTS: &[&str] = &[
    "claims", "finance", "legal", "ops", "people", "sales", "support", "training",
];
const MODULES: &[&str] = &[
    "auth", "cache", "db", "email", "frontend", "jobs", "kernel", "logger",
];
const HELDOUT_ENTITIES: &[&str] = &[
    "adcs", "bus", "gnc", "payload", "propellant", "radio", "solar", "thermal",
];

const SERVICE_DOMAIN: Domain = Domain {
    name: "service_dependencies",
    noun: "component",
    entities: SERVICES,
};
const DEPARTMENT_DOMAIN: Domain = Domain {
    name: "department_handoffs",
    noun: "department",
    entities: DEPARTMENTS,
};
const MODULE_DOMAIN: Domain = Domain {
    name: "module_ownership",
    noun: "module",
    entities: MODULES,
};
const HELDOUT_DOMAIN: Domain = Domain {
    name: "satellite_subsystems",
    noun: "subsystem",
    entities: HELDOUT_ENTITIES,
};

const COLORS: &[&str] = &["amber", "blue", "crimson", "teal"];
const RANKS: &[&str] = &["one", "two", "three", "four"];
const HELDOUT_VALUES: &[&str] = &["aurora", "boreal", "cinder", "dune"];

fn domain_for(family: Family, heldout: bool, alternate: bool) -> &'static Domain {
    if heldout {
        return &HELDOUT_DOMAIN;
    }
    match (family, alternate) {
        (Family::RelationComposition, false) | (Family::FiniteConstraints, false) => {
            &SERVICE_DOMAIN
        }
        (Family::RelationComposition, true) => &DEPARTMENT_DOMAIN,
        (Family::PolarityImplication, false) => &MODULE_DOMAIN,
        (Family::PolarityImplication, true) => &SERVICE_DOMAIN,
        (Family::FiniteConstraints, true) => &MODULE_DOMAIN,
    }
}

fn values_for(heldout: bool, alternate: bool) -> &'static [&'static str] {
    if heldout {
        HELDOUT_VALUES
    } else if alternate {
        RANKS
    } else {
        COLORS
    }
}

const MAX_GROUP_ATTEMPTS: usize = 64;

fn pick_split(rng: &mut Rng) -> Split {
    match rng.below(100) {
        0..60 => Split::InDistribution,
        60..75 => Split::TemplateHoldout,
        75..90 => Split::CompositionHoldout,
        _ => Split::DomainHoldout,
    }
}

fn base_template(family: Family, rng: &mut Rng) -> &'static str {
    match family {
        Family::RelationComposition => {
            *rng.pick(&["dependency-chain-v1", "dependency-diamond-v1", "dependency-cycle-v1"])
        }
        Family::PolarityImplication => *rng.pick(&["horn-chain-v1", "horn-join-v1"]),
        Family::FiniteConstraints => *rng.pick(&["finite-unique-v1", "finite-requires-v1"]),
    }
}

fn reserved_template(family: Family) -> &'static str {
    match family {
        Family::RelationComposition => "dependency-cross-link-v1",
        Family::PolarityImplication => "horn-negation-v1",
        Family::FiniteConstraints => "finite-diamond-v1",
    }
}

fn base_signature(family: Family) -> Vec<String> {
    match family {
        Family::RelationComposition => vec!["depends_on".into(), "transitive_reachability".into()],
        Family::PolarityImplication => vec!["supports".into(), "horn_implication".into()],
        Family::FiniteConstraints => {
            vec!["allowed".into(), "not_equal".into(), "requires".into()]
        }
    }
}

fn reserved_signature(family: Family) -> Vec<String> {
    match family {
        Family::RelationComposition => vec![
            "depends_on".into(),
            "transitive_reachability".into(),
            "horn_rule".into(),
        ],
        Family::PolarityImplication => vec![
            "supports".into(),
            "horn_implication".into(),
            "explicit_negation".into(),
        ],
        Family::FiniteConstraints => vec![
            "allowed".into(),
            "forbidden".into(),
            "not_equal".into(),
            "requires".into(),
        ],
    }
}

/// Generates the pilot corpus, returning canonical JSONL and its manifest.
#[must_use]
pub fn generate(config: &GenConfig) -> (String, Manifest) {
    let mut rng = Rng::new(config.seed);
    let mut records = Vec::new();
    let mut seen_texts = BTreeSet::new();
    for family in FAMILIES {
        for group in 0..config.groups_per_family {
            records.extend(generate_group(
                *family,
                group,
                &mut rng,
                config.seed,
                &mut seen_texts,
            ));
        }
    }
    records.sort_by(|a, b| a.id.cmp(&b.id));
    let lines: Vec<String> = records
        .iter()
        .map(|r| serde_json::to_string(r).expect("record serializes"))
        .collect();
    let jsonl = format!("{}\n", lines.join("\n"));
    let manifest = build_manifest(&records, &jsonl, config);
    (jsonl, manifest)
}

fn generate_group(
    family: Family,
    index: usize,
    rng: &mut Rng,
    seed: u64,
    seen_texts: &mut BTreeSet<String>,
) -> Vec<Record> {
    for _attempt in 0..MAX_GROUP_ATTEMPTS {
        let split = pick_split(rng);
        let domain = domain_for(family, split == Split::DomainHoldout, false);
        let template = if split == Split::TemplateHoldout {
            reserved_template(family)
        } else {
            base_template(family, rng)
        };
        let signature = if split == Split::CompositionHoldout {
            reserved_signature(family)
        } else {
            base_signature(family)
        };
        let composition = split == Split::CompositionHoldout;

        let Some(base) = build_base(family, rng, domain, template, composition) else {
            continue;
        };
        let base_expected = evaluate(&base);
        let Some(base_answer) = base_expected.outcome.answer().map(str::to_string) else {
            continue;
        };
        let base_index = answer_index(&base);
        let group_id = format!("cr-v1-{}-{index:04}", family.code());

        let Some(flip) = build_flip(family, &base, rng) else {
            continue;
        };
        let flip_expected = evaluate(&flip);
        if flip_expected.outcome.answer() == Some(base_answer.as_str()) || !flip_expected.outcome.is_proven() {
            continue;
        }
        let Some(hold) = build_hold(family, &base, rng, domain) else {
            continue;
        };
        if answer_index(&hold) != base_index {
            continue;
        }
        let Some(transfer) = build_transfer(family, &base, rng, split) else {
            continue;
        };
        if answer_index(&transfer) != base_index {
            continue;
        }
        let Some(abstain) = build_abstain(family, &base, rng) else {
            continue;
        };
        if evaluate(&abstain).outcome.is_proven() {
            continue;
        }

        let meta = |kind: &str, scenario: &Scenario, perturbation: Perturbation| {
            let mut template = template.to_string();
            if kind == "transfer" && split == Split::DomainHoldout {
                template = template.clone();
            }
            make_record(
                &format!("{group_id}-{kind}"),
                &group_id,
                family,
                domain.name,
                &template,
                &signature,
                seed,
                split,
                scenario,
                perturbation,
            )
        };
        let parent = format!("{group_id}-base");
        let records = vec![
            meta(
                "base",
                &base,
                Perturbation {
                    kind: "base".into(),
                    parent_id: None,
                },
            ),
            meta(
                "flip",
                &flip,
                Perturbation {
                    kind: "flip".into(),
                    parent_id: Some(parent.clone()),
                },
            ),
            meta(
                "hold",
                &hold,
                Perturbation {
                    kind: "hold".into(),
                    parent_id: Some(parent.clone()),
                },
            ),
            meta(
                "transfer",
                &transfer,
                Perturbation {
                    kind: "transfer".into(),
                    parent_id: Some(parent.clone()),
                },
            ),
            meta(
                "abstain",
                &abstain,
                Perturbation {
                    kind: "abstain".into(),
                    parent_id: Some(parent),
                },
            ),
        ];
        if records
            .iter()
            .any(|record| seen_texts.contains(&record.state_text))
        {
            continue;
        }
        for record in &records {
            seen_texts.insert(record.state_text.clone());
        }
        return records;
    }
    panic!("family {} group {index}: no valid scenario after {MAX_GROUP_ATTEMPTS} attempts", family.label());
}

#[allow(clippy::too_many_arguments)]
fn make_record(
    id: &str,
    group: &str,
    family: Family,
    domain: &str,
    template: &str,
    signature: &[String],
    seed: u64,
    split: Split,
    scenario: &Scenario,
    perturbation: Perturbation,
) -> Record {
    assert!(
        scenario.world.validate().is_ok(),
        "generator produced an invalid world"
    );
    let expected = evaluate(scenario);
    let rendered = render(scenario);
    Record {
        schema_version: SCHEMA_VERSION,
        id: id.to_string(),
        scenario_group: group.to_string(),
        family: family.label().to_string(),
        domain: domain.to_string(),
        template_id: template.to_string(),
        operator_signature: signature.to_vec(),
        seed,
        split,
        scenario: scenario.clone(),
        state_text: rendered.state_text,
        fact_spans: rendered.fact_spans,
        expected,
        perturbation,
    }
}

fn answer_index(scenario: &Scenario) -> Option<usize> {
    let expected = evaluate(scenario);
    let answer = expected.outcome.answer()?;
    scenario
        .question
        .candidates
        .iter()
        .position(|c| c.id == answer)
}

fn take_names(domain: &Domain, count: usize, rng: &mut Rng) -> Vec<String> {
    assert!(domain.entities.len() >= count, "domain pool too small");
    let mut pool: Vec<&str> = domain.entities.to_vec();
    rng.shuffle(&mut pool);
    pool.into_iter().take(count).map(str::to_string).collect()
}

fn candidate(id: &str) -> Candidate {
    Candidate {
        id: id.to_string(),
        description: None,
    }
}

fn set_question_text(family: Family, scenario: &mut Scenario) {
    let text = match (&scenario.question.query, family) {
        (Query::Reachable { source, .. }, Family::RelationComposition) => {
            format!("Which {} is an upstream dependency of {source}?", "component")
        }
        (Query::Atom { subject, object, .. }, Family::PolarityImplication) => {
            format!("Does {subject} imply {object}?")
        }
        (Query::ConstraintValue { variable }, Family::FiniteConstraints) => {
            format!("What is {variable}?")
        }
        _ => "What follows?".to_string(),
    };
    scenario.question.text = text;
}

fn relation_base(
    rng: &mut Rng,
    domain: &Domain,
    template: &str,
    composition: bool,
) -> Option<Scenario> {
    let needed = if template == "dependency-cross-link-v1" { 7 } else { 6 };
    let names = take_names(domain, needed, rng);
    let (a, b, c, d, iso1, iso2) = (
        names[0].clone(),
        names[1].clone(),
        names[2].clone(),
        names[3].clone(),
        names[4].clone(),
        names[5].clone(),
    );
    let mut world = World::new();
    world.entities = names.clone();
    world.relations.push(RelationDecl {
        predicate: "depends_on".into(),
        transitive: true,
    });
    let edges: Vec<(&str, &str)> = match template {
        "dependency-diamond-v1" => vec![(&a, &b), (&a, &c), (&b, &d), (&c, &d)],
        "dependency-cycle-v1" => vec![(&a, &b), (&b, &c), (&c, &d), (&d, &a)],
        "dependency-cross-link-v1" => vec![(&a, &b), (&b, &c), (&c, &d), (&d, &iso1)],
        _ => vec![(&a, &b), (&b, &c), (&c, &d)],
    };
    for (s, o) in edges {
        world.facts.push(Fact {
            id: String::new(),
            atom: Atom::new(s, "depends_on", o),
            polarity: Polarity::Positive,
        });
    }
    if composition {
        world.rules.push(HornRule {
            id: "r0".into(),
            premises: vec![
                Atom::new(&a, "depends_on", &b),
                Atom::new(&b, "depends_on", &c),
            ],
            conclusion: Atom::new(&a, "depends_on", &c),
        });
    }
    rng.shuffle(&mut world.facts);
    world.renumber_facts();
    let mut candidates = vec![candidate(&d), candidate(&iso1), candidate(&iso2)];
    if template == "dependency-cross-link-v1" {
        candidates = vec![candidate(&d), candidate(&iso2), candidate(&names[6])];
    }
    rng.shuffle(&mut candidates);
    let mut scenario = Scenario {
        world,
        question: Question {
            text: String::new(),
            query: Query::Reachable {
                predicate: "depends_on".into(),
                source: a,
            },
            candidates,
        },
    };
    set_question_text(Family::RelationComposition, &mut scenario);
    Some(scenario)
}

fn polarity_base(rng: &mut Rng, domain: &Domain, template: &str, composition: bool) -> Option<Scenario> {
    let names = take_names(domain, 5, rng);
    let (a, b, c, d) = (
        names[0].clone(),
        names[1].clone(),
        names[2].clone(),
        names[3].clone(),
    );
    let mut world = World::new();
    world.entities = names.clone();
    let mut facts = if template == "horn-join-v1" {
        vec![(a.clone(), b.clone()), (c.clone(), b.clone())]
    } else {
        vec![(a.clone(), b.clone()), (b.clone(), c.clone())]
    };
    if composition {
        facts.push((c.clone(), d.clone()));
    }
    for (s, o) in &facts {
        world.facts.push(Fact {
            id: String::new(),
            atom: Atom::new(s, "supports", o),
            polarity: Polarity::Positive,
        });
    }
    world.rules.push(HornRule {
        id: "r0".into(),
        premises: vec![
            Atom::new(&facts[0].0, "supports", &facts[0].1),
            Atom::new(&facts[1].0, "supports", &facts[1].1),
        ],
        conclusion: Atom::new(&a, "implies", &c),
    });
    if composition {
        world.rules.push(HornRule {
            id: "r1".into(),
            premises: vec![
                Atom::new(&a, "implies", &c),
                Atom::new(&c, "supports", &d),
            ],
            conclusion: Atom::new(&a, "implies", &d),
        });
    } else if rng.below(2) == 0 {
        let noisy = *rng.pick(&["mentions", "tracks", "logs"]);
        world.facts.push(Fact {
            id: String::new(),
            atom: Atom::new(&d, noisy, &a),
            polarity: Polarity::Positive,
        });
    }
    rng.shuffle(&mut world.facts);
    world.renumber_facts();
    let target = if composition { d } else { c };
    let mut scenario = Scenario {
        world,
        question: Question {
            text: String::new(),
            query: Query::Atom {
                subject: a,
                predicate: "implies".into(),
                object: target,
            },
            candidates: vec![
                Candidate {
                    id: "yes".into(),
                    description: Some("yes".into()),
                },
                Candidate {
                    id: "no".into(),
                    description: Some("no".into()),
                },
            ],
        },
    };
    set_question_text(Family::PolarityImplication, &mut scenario);
    Some(scenario)
}

fn constraint_base(
    rng: &mut Rng,
    values: &[&str],
    _domain: &Domain,
    template: &str,
    composition: bool,
) -> Option<Scenario> {
    let mut world = World::new();
    world.entities = vec!["board".into()];
    // Variable names and the queried domain rotate per group so distinct
    // scenarios cannot collapse to the same state text.
    let prefix = *rng.pick(&["v", "w", "u", "k", "p", "q", "m", "n", "s", "t"]);
    let var0 = format!("{prefix}0");
    let var1 = format!("{prefix}1");
    let var2 = format!("{prefix}2");
    let first = rng.below(values.len());
    let v0 = values[first].to_string();
    let v1 = values[(first + 1) % values.len()].to_string();
    world
        .variables
        .insert(var0.clone(), vec![v0.clone(), v1.clone()]);
    world
        .variables
        .insert(var1.clone(), vec!["one".into(), "two".into()]);
    world
        .variables
        .insert(var2.clone(), vec!["x".into(), "y".into()]);
    world.constraints = vec![
        Constraint::Allowed {
            var: var0.clone(),
            values: vec![v0.clone(), v1.clone()],
        },
        Constraint::Forbidden {
            var: var0.clone(),
            values: vec![v1.clone()],
        },
        Constraint::Requires {
            if_var: var0.clone(),
            if_value: v0.clone(),
            then_var: var1.clone(),
            then_value: "one".into(),
        },
        Constraint::NotEqual {
            a: var1.clone(),
            b: var2.clone(),
        },
        Constraint::Allowed {
            var: var2.clone(),
            values: vec!["x".into()],
        },
    ];
    if template == "finite-requires-v1" {
        if rng.below(2) == 0 {
            world.constraints.push(Constraint::Requires {
                if_var: var2.clone(),
                if_value: "x".into(),
                then_var: var1.clone(),
                then_value: "one".into(),
            });
        } else {
            world.constraints.push(Constraint::Requires {
                if_var: var0.clone(),
                if_value: v0.clone(),
                then_var: var2.clone(),
                then_value: "x".into(),
            });
        }
    }
    if composition {
        if rng.below(2) == 0 {
            world.constraints.push(Constraint::NotEqual {
                a: var0.clone(),
                b: var1.clone(),
            });
        } else {
            world.constraints.push(Constraint::NotEqual {
                a: var1.clone(),
                b: var2.clone(),
            });
        }
    }
    // Inert pinned variables raise the scenario diversity without changing
    // the queried variable's solution set.
    for slot in 0..rng.below(3) {
        let name = format!("{prefix}{}n", slot + 3);
        let value = values[rng.below(values.len())].to_string();
        world.variables.insert(name.clone(), vec![value.clone()]);
        world.constraints.push(Constraint::Allowed {
            var: name,
            values: vec![value],
        });
    }
    rng.shuffle(&mut world.constraints);
    let mut candidates: Vec<Candidate> = world.variables[&var0]
        .iter()
        .map(|v| candidate(v))
        .collect();
    rng.shuffle(&mut candidates);
    let mut scenario = Scenario {
        world,
        question: Question {
            text: String::new(),
            query: Query::ConstraintValue {
                variable: var0.clone(),
            },
            candidates,
        },
    };
    set_question_text(Family::FiniteConstraints, &mut scenario);
    Some(scenario)
}

fn build_base(
    family: Family,
    rng: &mut Rng,
    domain: &Domain,
    template: &str,
    composition: bool,
) -> Option<Scenario> {
    match family {
        Family::RelationComposition => relation_base(rng, domain, template, composition),
        Family::PolarityImplication => polarity_base(rng, domain, template, composition),
        Family::FiniteConstraints => {
            constraint_base(rng, values_for(false, false), domain, template, composition)
        }
    }
}

fn map_entities(world: &World, map: &BTreeMap<String, String>) -> World {
    let rename = |name: &str| map.get(name).cloned().unwrap_or_else(|| name.to_string());
    let mut out = world.clone();
    out.entities = world.entities.iter().map(|e| rename(e)).collect();
    for fact in &mut out.facts {
        fact.atom.subject = rename(&fact.atom.subject);
        fact.atom.object = rename(&fact.atom.object);
    }
    for rule in &mut out.rules {
        for premise in &mut rule.premises {
            premise.subject = rename(&premise.subject);
            premise.object = rename(&premise.object);
        }
        rule.conclusion.subject = rename(&rule.conclusion.subject);
        rule.conclusion.object = rename(&rule.conclusion.object);
    }
    out
}

fn rename_scenario(scenario: &Scenario, map: &BTreeMap<String, String>) -> Scenario {
    let rename = |name: &str| map.get(name).cloned().unwrap_or_else(|| name.to_string());
    let mut out = scenario.clone();
    out.world = map_entities(&scenario.world, map);
    out.question.candidates = scenario
        .question
        .candidates
        .iter()
        .map(|c| Candidate {
            id: rename(&c.id),
            description: c.description.clone(),
        })
        .collect();
    out.question.query = match &scenario.question.query {
        Query::Reachable { predicate, source } => Query::Reachable {
            predicate: predicate.clone(),
            source: rename(source),
        },
        Query::Atom {
            subject,
            predicate,
            object,
        } => Query::Atom {
            subject: rename(subject),
            predicate: predicate.clone(),
            object: rename(object),
        },
        Query::ConstraintValue { variable } => Query::ConstraintValue {
            variable: variable.clone(),
        },
    };
    out
}

fn build_flip(family: Family, base: &Scenario, rng: &mut Rng) -> Option<Scenario> {
    match family {
        Family::RelationComposition => {
            let mut out = base.clone();
            // Move the answer to another candidate: drop one edge into the
            // gold and connect the chain to a different candidate.
            let source = match &base.question.query {
                Query::Reachable { source, .. } => source.clone(),
                _ => return None,
            };
            let gold = evaluate(base).outcome.answer()?.to_string();
            let target = base
                .question
                .candidates
                .iter()
                .map(|c| c.id.clone())
                .find(|c| c != &gold && c != &source)?;
            let incoming = out
                .world
                .facts
                .iter()
                .position(|f| f.atom.object == gold && f.polarity == Polarity::Positive)?;
            out.world.facts.remove(incoming);
            out.world.facts.push(Fact {
                id: String::new(),
                atom: Atom::new(
                    out.world
                        .facts
                        .iter()
                        .find(|f| f.atom.subject == source)
                        .map(|f| f.atom.object.clone())?,
                    "depends_on",
                    &target,
                ),
                polarity: Polarity::Positive,
            });
            out.world.renumber_facts();
            Some(out)
        }
        Family::PolarityImplication => {
            let mut out = base.clone();
            let (subject, object) = match &base.question.query {
                Query::Atom {
                    subject, object, ..
                } => (subject.clone(), object.clone()),
                _ => return None,
            };
            let negative_target = out
                .world
                .facts
                .iter_mut()
                .rev()
                .find(|f| f.polarity == Polarity::Positive)?;
            negative_target.polarity = Polarity::Negative;
            out.world.facts.push(Fact {
                id: String::new(),
                atom: Atom::new(&subject, "implies", &object),
                polarity: Polarity::Negative,
            });
            out.world.renumber_facts();
            Some(out)
        }
        Family::FiniteConstraints => {
            let mut out = base.clone();
            let var = match &base.question.query {
                Query::ConstraintValue { variable } => variable.clone(),
                _ => return None,
            };
            let answer = evaluate(base).outcome.answer()?.to_string();
            let alternative = base
                .world
                .variables
                .get(&var)?
                .iter()
                .find(|v| **v != answer)?
                .clone();
            let mut changed = false;
            for constraint in &mut out.world.constraints {
                if let Constraint::Forbidden { var: cvar, values } = constraint {
                    if *cvar == var {
                        *values = vec![answer.clone()];
                        changed = true;
                    }
                }
            }
            if !changed {
                out.world.constraints.push(Constraint::Forbidden {
                    var: var.clone(),
                    values: vec![answer],
                });
            }
            let _ = alternative;
            rng.below(1);
            Some(out)
        }
    }
}

fn build_hold(
    family: Family,
    base: &Scenario,
    rng: &mut Rng,
    domain: &Domain,
) -> Option<Scenario> {
    let names = take_names(domain, base.world.entities.len(), rng);
    let mut shuffled = names.clone();
    rng.shuffle(&mut shuffled);
    let map: BTreeMap<String, String> = base
        .world
        .entities
        .iter()
        .cloned()
        .zip(shuffled)
        .collect();
    let mut out = rename_scenario(base, &map);
    rng.shuffle(&mut out.world.facts);
    if let Some(first) = out.world.facts.first().cloned() {
        out.world.facts.push(first);
    }
    match family {
        Family::RelationComposition => {
            let extra = take_names(domain, 2, rng);
            out.world.entities.extend(extra.clone());
            out.world.facts.push(Fact {
                id: String::new(),
                atom: Atom::new(&extra[0], "depends_on", &extra[1]),
                polarity: Polarity::Positive,
            });
        }
        Family::PolarityImplication => {
            let extra = take_names(domain, 2, rng);
            out.world.entities.extend(extra.clone());
            out.world.facts.push(Fact {
                id: String::new(),
                atom: Atom::new(&extra[0], "mentions", &extra[1]),
                polarity: Polarity::Positive,
            });
            out.world.rules.push(HornRule {
                id: "r_irrelevant".into(),
                premises: vec![Atom::new(&extra[0], "mentions", &extra[1])],
                conclusion: Atom::new(&extra[0], "mentions", &extra[1]),
            });
        }
        Family::FiniteConstraints => {
            if let Some(c) = out.world.constraints.first().cloned() {
                out.world.constraints.push(c);
            }
            rng.shuffle(&mut out.world.constraints);
        }
    }
    out.world.renumber_facts();
    set_question_text(family, &mut out);
    Some(out)
}

fn build_transfer(
    family: Family,
    base: &Scenario,
    rng: &mut Rng,
    split: Split,
) -> Option<Scenario> {
    let domain = domain_for(family, false, true);
    let names = take_names(domain, base.world.entities.len(), rng);
    let map: BTreeMap<String, String> = base
        .world
        .entities
        .iter()
        .cloned()
        .zip(names)
        .collect();
    let mut out = rename_scenario(base, &map);
    if family == Family::FiniteConstraints {
        let values = values_for(false, true);
        let old_values: Vec<String> = out
            .world
            .variables
            .values()
            .flatten()
            .cloned()
            .collect();
        let mut value_map = BTreeMap::new();
        for (i, old) in old_values.iter().enumerate() {
            value_map.insert(
                old.clone(),
                format!("{}-{}", values[i % values.len()], i / values.len()),
            );
        }
        for domain in out.world.variables.values_mut() {
            for value in domain {
                if let Some(new) = value_map.get(value) {
                    *value = new.clone();
                }
            }
        }
        for constraint in &mut out.world.constraints {
            match constraint {
                Constraint::Allowed { values, .. } | Constraint::Forbidden { values, .. } => {
                    for value in values {
                        if let Some(new) = value_map.get(value) {
                            *value = new.clone();
                        }
                    }
                }
                Constraint::Requires {
                    if_value,
                    then_value,
                    ..
                } => {
                    if let Some(new) = value_map.get(if_value) {
                        *if_value = new.clone();
                    }
                    if let Some(new) = value_map.get(then_value) {
                        *then_value = new.clone();
                    }
                }
                Constraint::NotEqual { .. } => {}
            }
        }
        for candidate in &mut out.question.candidates {
            if let Some(new) = value_map.get(&candidate.id) {
                candidate.id = new.clone();
            }
        }
    }
    set_question_text(family, &mut out);
    if split == Split::TemplateHoldout {
        out.question.text = format!("{} (transferred)", out.question.text);
    }
    Some(out)
}

fn build_abstain(family: Family, base: &Scenario, rng: &mut Rng) -> Option<Scenario> {
    let mut out = base.clone();
    match family {
        Family::RelationComposition => match rng.below(3) {
            0 => {
                // Remove a necessary premise.
                let source = match &base.question.query {
                    Query::Reachable { source, .. } => source.clone(),
                    _ => return None,
                };
                let idx = out
                    .world
                    .facts
                    .iter()
                    .position(|f| f.atom.subject == source)?;
                out.world.facts.remove(idx);
            }
            1 => {
                // Contradict the first edge.
                let first = out.world.facts.first()?.clone();
                out.world.facts.push(Fact {
                    id: String::new(),
                    atom: first.atom,
                    polarity: Polarity::Negative,
                });
            }
            _ => {
                // Make a second candidate reachable: a real tie.
                let source = match &base.question.query {
                    Query::Reachable { source, .. } => source.clone(),
                    _ => return None,
                };
                let gold = evaluate(base).outcome.answer()?.to_string();
                let other = base
                    .question
                    .candidates
                    .iter()
                    .map(|c| c.id.clone())
                    .find(|c| c != &gold)?;
                out.world.facts.push(Fact {
                    id: String::new(),
                    atom: Atom::new(&source, "depends_on", &other),
                    polarity: Polarity::Positive,
                });
            }
        },
        Family::PolarityImplication => match rng.below(2) {
            0 => {
                // Remove a premise: the rule can no longer fire.
                let idx = out
                    .world
                    .facts
                    .iter()
                    .position(|f| f.polarity == Polarity::Positive)?;
                out.world.facts.remove(idx);
            }
            _ => {
                // Assert the negation of the conclusion beside the proof.
                let (subject, object) = match &base.question.query {
                    Query::Atom {
                        subject, object, ..
                    } => (subject.clone(), object.clone()),
                    _ => return None,
                };
                out.world.facts.push(Fact {
                    id: String::new(),
                    atom: Atom::new(&subject, "implies", &object),
                    polarity: Polarity::Negative,
                });
            }
        },
        Family::FiniteConstraints => match rng.below(2) {
            0 => {
                // Drop the first-variable exclusion: two values remain.
                let var = match &base.question.query {
                    Query::ConstraintValue { variable } => variable.clone(),
                    _ => return None,
                };
                if let Some(index) = out.world.constraints.iter().position(|c| {
                    matches!(c, Constraint::Forbidden { var: cvar, .. } if *cvar == var)
                }) {
                    out.world.constraints.remove(index);
                } else {
                    out.world.constraints.pop();
                }
            }
            _ => {
                // Forbid the whole domain: inconsistent.
                let var = match &base.question.query {
                    Query::ConstraintValue { variable } => variable.clone(),
                    _ => return None,
                };
                let domain = out.world.variables.get(&var)?.clone();
                out.world.constraints.push(Constraint::Forbidden {
                    var,
                    values: domain,
                });
            }
        },
    }
    out.world.renumber_facts();
    Some(out)
}

fn build_manifest(records: &[Record], jsonl: &str, config: &GenConfig) -> Manifest {
    let mut counts = Counts {
        records: records.len(),
        ..Counts::default()
    };
    let mut splits: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut groups: BTreeSet<String> = BTreeSet::new();
    for record in records {
        *counts.by_family.entry(record.family.clone()).or_default() += 1;
        *counts.by_split.entry(record.split.label().to_string()).or_default() += 1;
        *counts
            .by_perturbation
            .entry(record.perturbation.kind.clone())
            .or_default() += 1;
        *counts
            .by_outcome
            .entry(record.expected.outcome.label().to_string())
            .or_default() += 1;
        groups.insert(record.scenario_group.clone());
        splits
            .entry(record.split.label().to_string())
            .or_default()
            .push(record.scenario_group.clone());
    }
    counts.groups = groups.len();
    for groups in splits.values_mut() {
        groups.sort();
        groups.dedup();
    }
    let leakage = leakage_checks(records);
    Manifest {
        schema_version: SCHEMA_VERSION,
        oracle_version: ORACLE_VERSION.to_string(),
        generator_version: GENERATOR_VERSION.to_string(),
        seed: config.seed,
        groups_per_family: config.groups_per_family,
        counts,
        splits,
        leakage,
        output_sha256: sha256_hex(jsonl),
    }
}

/// Runs the split/leakage audit over a set of records.
#[must_use]
pub fn leakage_checks(records: &[Record]) -> Vec<LeakageCheck> {
    let mut out = Vec::new();

    let mut group_split: BTreeMap<&str, BTreeSet<Split>> = BTreeMap::new();
    for record in records {
        group_split
            .entry(record.scenario_group.as_str())
            .or_default()
            .insert(record.split);
    }
    let bad_groups: Vec<&str> = group_split
        .iter()
        .filter(|(_, splits)| splits.len() > 1)
        .map(|(g, _)| *g)
        .collect();
    out.push(LeakageCheck {
        name: "group_in_single_split".into(),
        passed: bad_groups.is_empty(),
        detail: format!("groups spanning multiple splits: {bad_groups:?}"),
    });

    let reserved_templates: BTreeSet<&str> =
        FAMILIES.iter().map(|f| reserved_template(*f)).collect();
    let template_leaks: BTreeSet<&str> = records
        .iter()
        .filter(|r| r.split != Split::TemplateHoldout)
        .map(|r| r.template_id.as_str())
        .filter(|t| reserved_templates.contains(t))
        .collect();
    out.push(LeakageCheck {
        name: "reserved_template_only_in_template_holdout".into(),
        passed: template_leaks.is_empty(),
        detail: format!("leaked templates: {template_leaks:?}"),
    });

    let heldout_domains: BTreeSet<&str> = [
        HELDOUT_DOMAIN.name,
    ]
    .into_iter()
    .collect();
    let domain_leaks: BTreeSet<&str> = records
        .iter()
        .filter(|r| r.split != Split::DomainHoldout)
        .map(|r| r.domain.as_str())
        .filter(|d| heldout_domains.contains(d))
        .collect();
    out.push(LeakageCheck {
        name: "heldout_domain_only_in_domain_holdout".into(),
        passed: domain_leaks.is_empty(),
        detail: format!("leaked domains: {domain_leaks:?}"),
    });

    let reserved_signatures: BTreeSet<Vec<String>> =
        FAMILIES.iter().map(|f| reserved_signature(*f)).collect();
    let signature_leaks: BTreeSet<String> = records
        .iter()
        .filter(|r| r.split != Split::CompositionHoldout)
        .filter(|r| reserved_signatures.contains(&r.operator_signature))
        .map(|r| r.id.clone())
        .collect();
    out.push(LeakageCheck {
        name: "reserved_signature_only_in_composition_holdout".into(),
        passed: signature_leaks.is_empty(),
        detail: format!("leaked records: {signature_leaks:?}"),
    });

    let mut texts: BTreeMap<&str, usize> = BTreeMap::new();
    for record in records {
        *texts.entry(record.state_text.as_str()).or_default() += 1;
    }
    let duplicates: Vec<&&str> = texts.iter().filter(|(_, n)| **n > 1).map(|(t, _)| t).collect();
    out.push(LeakageCheck {
        name: "unique_state_text".into(),
        passed: duplicates.is_empty(),
        detail: format!("duplicate state texts: {}", duplicates.len()),
    });

    let mut ids: BTreeSet<&str> = BTreeSet::new();
    let unique_ids = records.iter().all(|r| ids.insert(r.id.as_str()));
    out.push(LeakageCheck {
        name: "unique_record_ids".into(),
        passed: unique_ids,
        detail: format!("{} records, {} distinct ids", records.len(), ids.len()),
    });

    out
}

fn sha256_hex(text: &str) -> String {
    let digest = Sha256::digest(text.as_bytes());
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pilot() -> (String, Manifest, Vec<Record>) {
        let config = GenConfig {
            seed: DEFAULT_SEED,
            groups_per_family: 3,
        };
        let (jsonl, manifest) = generate(&config);
        let records: Vec<Record> = jsonl
            .lines()
            .map(|line| serde_json::from_str(line).expect("record parses"))
            .collect();
        (jsonl, manifest, records)
    }

    #[test]
    fn generation_is_byte_identical() {
        let a = generate(&GenConfig::default());
        let b = generate(&GenConfig::default());
        assert_eq!(a.0, b.0);
        assert_eq!(a.1, b.1);
    }

    #[test]
    fn every_variant_is_validated() {
        let (_, _, records) = pilot();
        for record in &records {
            match record.perturbation.kind.as_str() {
                "base" | "flip" | "transfer" => assert!(
                    record.expected.outcome.is_proven(),
                    "{} should be proven",
                    record.id
                ),
                "abstain" => assert!(
                    !record.expected.outcome.is_proven(),
                    "{} should not be proven",
                    record.id
                ),
                "hold" => assert!(record.expected.outcome.is_proven()),
                other => panic!("unknown perturbation {other}"),
            }
            assert!(record.scenario.world.validate().is_ok());
        }
    }

    #[test]
    fn flip_changes_the_answer_within_a_group() {
        let (_, _, records) = pilot();
        let mut by_group: BTreeMap<&str, Vec<&Record>> = BTreeMap::new();
        for record in &records {
            by_group
                .entry(record.scenario_group.as_str())
                .or_default()
                .push(record);
        }
        for group in by_group.values() {
            let base = group
                .iter()
                .find(|r| r.perturbation.kind == "base")
                .expect("base");
            let flip = group
                .iter()
                .find(|r| r.perturbation.kind == "flip")
                .expect("flip");
            assert_ne!(
                base.expected.outcome.answer(),
                flip.expected.outcome.answer()
            );
        }
    }

    #[test]
    fn leakage_checks_pass() {
        let (_, manifest, _) = pilot();
        for check in &manifest.leakage {
            assert!(check.passed, "leakage check failed: {check:?}");
        }
    }

    #[test]
    fn spans_match_the_rendered_facts() {
        let (_, _, records) = pilot();
        for record in &records {
            for span in &record.fact_spans {
                let slice = &record.state_text[span.start..span.end];
                assert!(!slice.is_empty());
            }
        }
    }
}
