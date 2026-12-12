//! The deterministic relational solver: proven answers from extracted
//! facts, delegating everything it cannot prove (PLANNING.md §43 —
//! never invoke a more expensive mechanism when a cheaper one decides,
//! and never let a cheaper one guess).
//!
//! [`RelationalSolver`] wraps any [`Classifier`]. For each choice
//! question it extracts relational facts from the state text
//! ([`crate::facts`]) and runs every operator whose facts are present.
//! Each operator computes over the **whole** extracted structure, either
//! proving one unique answer — by transitive closure, aggregation, or
//! ordering, plain deterministic arithmetic — or abstaining; the proof
//! only stands if its answer is among the question's candidates. The
//! solver answers only when at least one operator proves an answer and
//! every proven answer agrees; anything else delegates to the inner
//! classifier, unchanged.
//!
//! # Why this is safe on hostile input
//!
//! Facts enter only through the exact grammar in [`crate::facts`]; the
//! operators then do closed-form set/array work over those facts, never
//! over raw text. Proofs are computed globally before the candidate
//! check, so a candidate set that narrowed the true answer away is
//! answered with a delegation, never with a second-best guess.
//!
//! The five operators are general ops-analytics primitives — root cause
//! over a dependency graph, healthiest group by count, first to restore
//! under ordering constraints, soonest deadline, most recent event — not
//! fixtures for any particular question: they fire on whatever question
//! has the facts that make a proof possible, and they must agree when
//! several fire at once.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use opencodifier_core::{
    Candidate, CandidateId, ChoiceQuestion, DecisionQuestion, Distribution, State,
};

use crate::classifier::{Classifier, LexicalClassifier};
use crate::error::EngineError;
use crate::facts::{
    ConstraintEvidence, EvidenceAtom, Health, RelationalFact, Timestamp, extract,
    extract_constraint_evidence, extract_dependency_evidence, extract_horn_evidence,
};
use crate::proof::{Premise, ProofBuilder, ProofInput, verify};

/// A classifier that answers what it can prove and delegates the rest.
#[derive(Debug)]
pub struct RelationalSolver {
    inner: Arc<dyn Classifier>,
    model_id: String,
}

impl RelationalSolver {
    /// Wraps `inner`: proofs are tried first, delegation is the fallback.
    ///
    /// The model id composes both layers (solver + inner), so a swap or
    /// refit of either produces a distinct cache key (PLANNING.md §64).
    #[must_use]
    pub fn new(inner: Arc<dyn Classifier>) -> Self {
        Self { model_id: format!("relational-v2|{}", inner.model_id()), inner }
    }

    /// The solver over the built-in lexical classifier — the fully
    /// deterministic, zero-ML decision stack.
    #[must_use]
    pub fn lexical() -> Self {
        Self::new(Arc::new(LexicalClassifier::new()))
    }

    /// The unique proven answer for `question`, if the facts prove one.
    ///
    /// Every operator whose facts are present must agree on the same
    /// single candidate; a lone dissent or any ambiguity means no proof.
    fn prove(question: &ChoiceQuestion, state: &State) -> Option<String> {
        let facts = extract(state.text());
        let candidates: Vec<&str> =
            question.candidates().iter().map(Candidate::id).map(CandidateId::as_str).collect();
        let mut proven: Vec<String> = Vec::new();
        if !facts.is_empty() {
            proven.extend(
                [
                    root_cause(&facts, &candidates),
                    healthiest(&facts, &candidates),
                    first_restored(&facts, &candidates),
                    soonest_deadline(&facts, &candidates),
                    most_recent_event(&facts, &candidates),
                ]
                .into_iter()
                .flatten(),
            );
        }
        if let Some(answer) = horn_implication(question, state) {
            proven.push(answer);
        }
        if let Some(answer) = finite_constraints(question, state) {
            proven.push(answer);
        }
        if let Some(answer) = relation_reachability(question, state) {
            proven.push(answer);
        }
        let first = proven.first()?;
        proven.iter().all(|answer| answer == first).then(|| first.clone())
    }
}

impl Classifier for RelationalSolver {
    /// A proven distribution: mass `1.0` on the proven candidate, `0.0`
    /// on the rest, in candidate order. Everything else — non-choice
    /// questions, no provable answer, a proof outside the candidate set —
    /// delegates to the inner classifier untouched.
    fn decide(
        &self,
        state: &State,
        question: &DecisionQuestion,
    ) -> Result<Distribution, EngineError> {
        let DecisionQuestion::Choice(choice) = question else {
            return self.inner.decide(state, question);
        };
        if dependency_conflict(choice, state) {
            // Contradicted dependency evidence must not be accepted with
            // confidence; a uniform distribution routes through the
            // existing policy (verify/abstain) without a new outcome.
            let count = u32::try_from(choice.candidates().len().max(1)).map_or(1.0, f64::from);
            let pairs: Vec<(String, f64)> = choice
                .candidates()
                .iter()
                .map(|candidate| (candidate.id().as_str().to_owned(), 1.0 / count))
                .collect();
            return Distribution::from_pairs(pairs).map_err(|error| {
                EngineError::InvalidDistribution {
                    question: question.id().to_string(),
                    reason: error.to_string(),
                }
            });
        }
        let Some(answer) = Self::prove(choice, state) else {
            return self.inner.decide(state, question);
        };
        let pairs: Vec<(String, f64)> = choice
            .candidates()
            .iter()
            .map(|candidate| {
                let probability = if candidate.id().as_str() == answer { 1.0 } else { 0.0 };
                (candidate.id().as_str().to_owned(), probability)
            })
            .collect();
        Distribution::from_pairs(pairs).map_err(|error| EngineError::InvalidDistribution {
            question: question.id().to_string(),
            reason: error.to_string(),
        })
    }

    fn model_id(&self) -> &str {
        &self.model_id
    }
}

/// A derivation recorded while forward-chaining, rebuilt into a minimal
/// certificate afterwards (only the ancestors of the proved atom).
#[derive(Debug, Clone)]
enum Derivation {
    /// A stated positive relation, by extractor index.
    Fact(usize),
    /// A rule application, by rule index, over premise derivations.
    Rule {
        /// Rule index in the private extractor sequence.
        rule: usize,
        /// Derivations of the rule's premises, in the rule's order.
        premises: Vec<Self>,
    },
}

/// Rebuilds `derivation` into `builder`, returning the premise that
/// proves it. The resulting certificate's last node is the root.
fn emit(
    builder: &mut ProofBuilder,
    derivation: &Derivation,
    relations: &[crate::facts::SpannedRelation],
    rules: &[crate::facts::SpannedRule],
) -> Option<Premise> {
    match derivation {
        Derivation::Fact(index) => {
            let relation = relations.get(*index)?;
            Some(Premise::Leaf(builder.relation(*index, relation)))
        }
        Derivation::Rule { rule, premises } => {
            let rule_evidence = rules.get(*rule)?;
            let proved: Option<Vec<Premise>> =
                premises.iter().map(|premise| emit(builder, premise, relations, rules)).collect();
            let proved = proved?;
            let leaf = builder.rule(*rule, rule_evidence);
            Some(Premise::Node(builder.horn(leaf, proved, rule_evidence.conclusion.clone())))
        }
    }
}

/// Horn implication: forward-chains the private rule evidence and answers
/// only from a certificate the independent verifier accepts.
///
/// The queried atom is selected from the question text: exactly two
/// distinct entity names must occur there, in order. A derived target
/// that is also explicitly denied anywhere delegates, as do ambiguity,
/// a proof outside the ballot and a failed verification.
fn horn_implication(question: &ChoiceQuestion, state: &State) -> Option<String> {
    let (relations, rules) = extract_horn_evidence(state.text());
    if relations.is_empty() && rules.is_empty() {
        return None;
    }
    let mut names: BTreeSet<&str> = BTreeSet::new();
    for relation in &relations {
        names.insert(relation.atom.subject.as_str());
        names.insert(relation.atom.object.as_str());
    }
    for rule in &rules {
        for premise in &rule.premises {
            names.insert(premise.subject.as_str());
            names.insert(premise.object.as_str());
        }
        names.insert(rule.conclusion.subject.as_str());
        names.insert(rule.conclusion.object.as_str());
    }
    let mentioned = question_entities(question.text(), &names);
    let [subject, object] = mentioned.as_slice() else {
        return None;
    };
    let target = EvidenceAtom::new(subject.clone(), "implies", object.clone());

    let mut derived: BTreeMap<EvidenceAtom, Derivation> = BTreeMap::new();
    let mut denied: BTreeMap<EvidenceAtom, usize> = BTreeMap::new();
    for (index, relation) in relations.iter().enumerate() {
        if relation.positive {
            derived.entry(relation.atom.clone()).or_insert(Derivation::Fact(index));
        } else {
            denied.entry(relation.atom.clone()).or_insert(index);
        }
    }
    let cap = relations.len() + rules.len() + 8;
    for _ in 0..cap {
        let mut changed = false;
        for (index, rule) in rules.iter().enumerate() {
            if derived.contains_key(&rule.conclusion) {
                continue;
            }
            let premises: Option<Vec<Derivation>> =
                rule.premises.iter().map(|atom| derived.get(atom).cloned()).collect();
            let Some(premises) = premises else { continue };
            derived.insert(rule.conclusion.clone(), Derivation::Rule { rule: index, premises });
            changed = true;
        }
        if !changed {
            break;
        }
    }
    // Unresolved positive/negative conflict anywhere delegates: a unique
    // proof must not be manufactured beside a contradiction.
    if denied.keys().any(|atom| derived.contains_key(atom)) {
        return None;
    }
    let input = ProofInput {
        relations,
        rules,
        domains: Vec::new(),
        constraints: Vec::new(),
        transitive: Vec::new(),
        candidates: question.candidates().iter().map(|c| c.id().as_str().to_string()).collect(),
        query: target.clone(),
    };
    if let Some(proof) = derived.get(&target) {
        let mut builder = ProofBuilder::default();
        emit(&mut builder, proof, &input.relations, &input.rules)?;
        let certificate = builder.finish("yes".into())?;
        verify(&certificate, &input).ok()?;
        return Some("yes".into());
    }
    let index = *denied.get(&target)?;
    let mut builder = ProofBuilder::default();
    let leaf = builder.relation(index, &input.relations[index]);
    builder.negation(leaf, target);
    let certificate = builder.finish("no".into())?;
    verify(&certificate, &input).ok()?;
    Some("no".into())
}

/// Enumerates the finite-domain evidence and returns the assignment only
/// when exactly one solution exists and the space is within the pilot
/// bounds. This is the proposer's own search; the verifier re-derives
/// uniqueness independently in `proof`.
fn solve_decided(
    domains: &[crate::facts::SpannedDomain],
    constraints: &[crate::facts::SpannedConstraint],
    target: &str,
) -> Option<String> {
    let mut domain: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for entry in domains {
        match domain.get(&entry.var) {
            Some(existing) if existing != &entry.values => return None,
            Some(_) => {}
            None => {
                domain.insert(entry.var.clone(), entry.values.clone());
            }
        }
    }
    if domain.len() > 8 || domain.values().any(|d| d.is_empty() || d.len() > 4) {
        return None;
    }
    if domain.values().map(Vec::len).product::<usize>() > 65_536 {
        return None;
    }
    let vars: Vec<(&String, &Vec<String>)> = domain.iter().collect();
    let mut solutions: Vec<BTreeMap<String, String>> = Vec::new();
    let mut current = BTreeMap::new();
    enumerate_assignments(&vars, 0, constraints, &mut current, &mut solutions);
    let first = solutions.first()?.get(target)?.clone();
    solutions.iter().all(|assignment| assignment.get(target) == Some(&first)).then_some(first)
}

fn enumerate_assignments(
    vars: &[(&String, &Vec<String>)],
    at: usize,
    constraints: &[crate::facts::SpannedConstraint],
    current: &mut BTreeMap<String, String>,
    out: &mut Vec<BTreeMap<String, String>>,
) {
    if at == vars.len() {
        let value = |name: &str| current.get(name).map(String::as_str);
        let holds = constraints.iter().all(|c| match &c.constraint {
            ConstraintEvidence::Allowed { var, values } => {
                value(var).is_some_and(|v| values.iter().any(|x| x == v))
            }
            ConstraintEvidence::Forbidden { var, values } => {
                value(var).is_some_and(|v| !values.iter().any(|x| x == v))
            }
            ConstraintEvidence::NotEqual { a, b } => value(a) != value(b),
            ConstraintEvidence::Requires { if_var, if_value, then_var, then_value } => {
                value(if_var) != Some(if_value) || value(then_var) == Some(then_value)
            }
        });
        if holds {
            out.push(current.clone());
        }
        return;
    }
    let (name, values) = vars[at];
    for value in values {
        current.insert(name.clone(), value.clone());
        enumerate_assignments(vars, at + 1, constraints, current, out);
    }
    current.remove(name);
}

/// Finite-domain constraints: answers a variable's value only from a
/// `ConstraintUnique` certificate the independent verifier accepts.
///
/// The variable is selected from the question text; exactly one declared
/// variable must occur there. Ambiguous evidence, no solution, several
/// solutions or a value outside the ballot all delegate.
fn finite_constraints(question: &ChoiceQuestion, state: &State) -> Option<String> {
    let (domains, constraints) = extract_constraint_evidence(state.text());
    if domains.is_empty() {
        return None;
    }
    let names: BTreeSet<&str> = domains.iter().map(|d| d.var.as_str()).collect();
    let mentioned = question_entities(question.text(), &names);
    let [var] = mentioned.as_slice() else {
        return None;
    };
    let value = solve_decided(&domains, &constraints, var)?;
    let candidates: Vec<String> =
        question.candidates().iter().map(|c| c.id().as_str().to_string()).collect();
    if !candidates.contains(&value) {
        return None;
    }
    let domain_index = domains.iter().position(|d| &d.var == var)?;
    let input = ProofInput {
        relations: Vec::new(),
        rules: Vec::new(),
        domains: domains.clone(),
        constraints: constraints.clone(),
        transitive: Vec::new(),
        candidates,
        query: EvidenceAtom::new(var, "value", ""),
    };
    let mut builder = ProofBuilder::default();
    let domain_leaf = builder.domain(domain_index, &domains[domain_index]);
    let constraint_leaves: Vec<usize> = constraints
        .iter()
        .enumerate()
        .map(|(index, constraint)| builder.constraint(index, constraint))
        .collect();
    builder.constraint_unique(
        domain_leaf,
        constraint_leaves,
        EvidenceAtom::new(var, "value", value.clone()),
    );
    let certificate = builder.finish(value.clone())?;
    verify(&certificate, &input).ok()?;
    Some(value)
}

/// True when the question asks about dependencies and the evidence states
/// the same edge both positively and negatively. Closed and private: no
/// other question family is affected.
fn dependency_conflict(question: &ChoiceQuestion, state: &State) -> bool {
    let lowered = question.text().to_ascii_lowercase();
    if !(lowered.contains("dependency")
        || lowered.contains("upstream")
        || lowered.contains("depends"))
    {
        return false;
    }
    let relations = extract_dependency_evidence(state.text());
    let positive: BTreeSet<(&str, &str)> = relations
        .iter()
        .filter(|r| r.positive)
        .map(|r| (r.atom.subject.as_str(), r.atom.object.as_str()))
        .collect();
    relations
        .iter()
        .filter(|r| !r.positive)
        .any(|r| positive.contains(&(r.atom.subject.as_str(), r.atom.object.as_str())))
}

/// Reachability over stated dependencies: answers which ballot candidate is
/// reachable from the question's source, only from a verified
/// `DependsEdge`/`DependsTransitive` certificate.
///
/// The operator is gated on a dependency cue in the question text and on a
/// single source entity that is not itself a candidate. Multiple reachable
/// candidates (a tie), no reachable candidate or any verification failure
/// delegate.
fn relation_reachability(question: &ChoiceQuestion, state: &State) -> Option<String> {
    let asked = question.text();
    let lowered = asked.to_ascii_lowercase();
    if !(lowered.contains("dependency")
        || lowered.contains("upstream")
        || lowered.contains("depends"))
    {
        return None;
    }
    let relations = extract_dependency_evidence(state.text());
    if relations.is_empty() {
        return None;
    }
    let candidates: Vec<String> =
        question.candidates().iter().map(|c| c.id().as_str().to_string()).collect();
    let names: BTreeSet<&str> =
        relations.iter().flat_map(|r| [r.atom.subject.as_str(), r.atom.object.as_str()]).collect();
    let mentioned = question_entities(asked, &names);
    let sources: Vec<&String> =
        mentioned.iter().filter(|name| !candidates.contains(name)).collect();
    let [source] = sources.as_slice() else {
        return None;
    };
    let source = source.as_str();

    let mut adjacency: BTreeMap<&str, Vec<(&str, usize)>> = BTreeMap::new();
    let mut denied: BTreeSet<(&str, &str)> = BTreeSet::new();
    for (index, relation) in relations.iter().enumerate() {
        if relation.positive {
            adjacency
                .entry(relation.atom.subject.as_str())
                .or_default()
                .push((relation.atom.object.as_str(), index));
        } else {
            denied.insert((relation.atom.subject.as_str(), relation.atom.object.as_str()));
        }
    }
    let mut parent: BTreeMap<&str, (&str, usize)> = BTreeMap::new();
    let mut seen: BTreeSet<&str> = BTreeSet::new();
    let mut queue: std::collections::VecDeque<&str> = std::collections::VecDeque::new();
    seen.insert(source);
    queue.push_back(source);
    while let Some(node) = queue.pop_front() {
        for (next, index) in adjacency.get(node).cloned().unwrap_or_default() {
            if seen.insert(next) {
                parent.insert(next, (node, index));
                queue.push_back(next);
            }
        }
    }
    let reachable: Vec<&String> =
        candidates.iter().filter(|c| parent.contains_key(c.as_str())).collect();
    let [target] = reachable.as_slice() else {
        return None;
    };
    let target = (*target).clone();

    let mut nodes: Vec<&str> = vec![target.as_str()];
    let mut edges: Vec<usize> = Vec::new();
    let mut cursor = target.as_str();
    while cursor != source {
        let (previous, index) = *parent.get(cursor)?;
        edges.push(index);
        nodes.push(previous);
        cursor = previous;
    }
    nodes.reverse();
    edges.reverse();
    if nodes.windows(2).any(|pair| denied.contains(&(pair[0], pair[1]))) {
        return None;
    }

    let input = ProofInput {
        relations: relations.clone(),
        rules: Vec::new(),
        domains: Vec::new(),
        constraints: Vec::new(),
        transitive: vec!["depends_on".into()],
        candidates,
        query: EvidenceAtom::new(source, "reachable", ""),
    };
    let mut builder = ProofBuilder::default();
    let first = edges[0];
    let leaf = builder.relation(first, &relations[first]);
    let mut root = builder.edge(leaf, EvidenceAtom::new(nodes[0], "depends_on", nodes[1]));
    for step in 1..edges.len() {
        let index = edges[step];
        let leaf = builder.relation(index, &relations[index]);
        root = builder.transitive(
            root,
            Premise::Leaf(leaf),
            EvidenceAtom::new(nodes[0], "depends_on", nodes[step + 1]),
        );
    }
    let certificate = builder.finish(target.clone())?;
    verify(&certificate, &input).ok()?;
    Some(target)
}

/// Entity names mentioned in `text`, in order, deduplicated.
fn question_entities(text: &str, names: &BTreeSet<&str>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for token in text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '-')) {
        if token.is_empty() || !names.contains(token) {
            continue;
        }
        if !out.iter().any(|name| name == token) {
            out.push(token.to_string());
        }
    }
    out
}

/// The single member of a single-element list, as an owned string.
fn only(candidates: &[&str]) -> Option<String> {
    match candidates {
        [single] => Some((*single).to_owned()),
        _ => None,
    }
}

/// Root cause (dependency graphs): the unique failing node that has
/// dependents and is not itself caused by another failing node, provided
/// it is a candidate.
///
/// With edges `dependent depends on dependency`, a failure at `d` breaks
/// everything that transitively depends on `d`. The root cause of a set
/// of failures is the failing node nothing else failing leads to: it has
/// at least one dependent, and no *other* failing node is among its
/// transitive dependencies. Two such nodes, or none, means no proof.
fn root_cause(facts: &[RelationalFact], candidates: &[&str]) -> Option<String> {
    let mut dependents_of: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    let mut dependencies_of: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    let mut failing: BTreeSet<&str> = BTreeSet::new();
    for fact in facts {
        match fact {
            RelationalFact::DependsOn { dependent, dependency } => {
                dependents_of.entry(dependency.as_str()).or_default().push(dependent.as_str());
                dependencies_of.entry(dependent.as_str()).or_default().push(dependency.as_str());
            }
            RelationalFact::Health { entity, status: Health::Down } => {
                failing.insert(entity.as_str());
            }
            _ => {}
        }
    }
    if failing.is_empty() || dependents_of.is_empty() {
        return None;
    }
    // Every transitive dependency of `start`, via DFS.
    let transitive_dependencies = |start: &str| -> BTreeSet<&str> {
        let mut seen = BTreeSet::new();
        let mut stack: Vec<&str> = dependencies_of.get(start).cloned().unwrap_or_default();
        while let Some(next) = stack.pop() {
            if seen.insert(next) {
                stack.extend(dependencies_of.get(next).cloned().unwrap_or_default());
            }
        }
        seen
    };
    let roots: Vec<&str> = failing
        .iter()
        .copied()
        .filter(|node| {
            dependents_of.get(*node).is_some_and(|deps| !deps.is_empty())
                && !transitive_dependencies(node)
                    .into_iter()
                    .any(|dependency| dependency != *node && failing.contains(dependency))
        })
        .collect();
    let root = only(roots.as_slice())?;
    candidates.contains(&root.as_str()).then_some(root)
}

/// Healthiest group (aggregation): the unique entity with the most
/// `healthy` reports, strictly ahead of every other entity and a
/// candidate.
///
/// Counts come from both forms — "X is healthy" and "X: healthy,
/// healthy, down" — so single-entity statuses and group reports
/// aggregate uniformly. A tie, a board where nobody is healthy, or a
/// winner outside the candidate set means no proof.
fn healthiest(facts: &[RelationalFact], candidates: &[&str]) -> Option<String> {
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for fact in facts {
        match fact {
            RelationalFact::Health { entity, status: Health::Healthy } => {
                *counts.entry(entity.as_str()).or_default() += 1;
            }
            RelationalFact::HealthList { entity, statuses } => {
                let healthy = statuses.iter().filter(|status| **status == Health::Healthy).count();
                *counts.entry(entity.as_str()).or_default() += healthy;
            }
            _ => {}
        }
    }
    let mut ranked: Vec<(&str, usize)> = counts.into_iter().collect();
    ranked.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
    let (best, best_count) = ranked.first().copied()?;
    // Strictly ahead of the runner-up, and actually healthy at all.
    if best_count == 0 || ranked.len() > 1 && best_count <= ranked[1].1 {
        return None;
    }
    candidates.contains(&best).then(|| best.to_owned())
}

/// First to restore (ordering): the unique entity that gates at least
/// one other component, waits for none, and is a candidate.
///
/// "`later` comes back online only after `earlier`" means `later` waits
/// on `earlier`. The first component online is one that appears as
/// `earlier` somewhere — it actually gates something — and never as
/// `later`. Two such entities, none, or a winner outside the candidate
/// set means no proof.
fn first_restored(facts: &[RelationalFact], candidates: &[&str]) -> Option<String> {
    let mut waits_on_anything: BTreeSet<&str> = BTreeSet::new();
    let mut gates_something: BTreeSet<&str> = BTreeSet::new();
    for fact in facts {
        if let RelationalFact::RestoresAfter { later, earlier } = fact {
            waits_on_anything.insert(later.as_str());
            gates_something.insert(earlier.as_str());
        }
    }
    let first: Vec<&str> = gates_something.difference(&waits_on_anything).copied().collect();
    let first = only(first.as_slice())?;
    candidates.contains(&first.as_str()).then(|| first.clone())
}

/// Soonest deadline (temporal ordering): the unique entity whose
/// deadline falls strictly earlier than every other deadline, and a
/// candidate.
///
/// An entity's own deadlines rank by their earliest one — a second,
/// later deadline on the same entity does not make it less urgent. A
/// tie between two entities means no proof: "which is due first" is
/// undecidable when two are due at the same moment.
fn soonest_deadline(facts: &[RelationalFact], candidates: &[&str]) -> Option<String> {
    let mut deadlines: BTreeMap<&str, Vec<Timestamp>> = BTreeMap::new();
    for fact in facts {
        if let RelationalFact::Deadline { entity, at } = fact {
            deadlines.entry(entity.as_str()).or_default().push(*at);
        }
    }
    let mut ranked: Vec<(&str, Timestamp)> = deadlines
        .into_iter()
        .filter_map(|(entity, times)| times.into_iter().min().map(|at| (entity, at)))
        .collect();
    if ranked.is_empty() {
        return None;
    }
    ranked.sort_by(|a, b| a.1.cmp(&b.1).then_with(|| a.0.cmp(b.0)));
    let (soonest, at) = ranked[0];
    if ranked.len() > 1 && ranked[1].1 == at {
        return None;
    }
    candidates.contains(&soonest).then(|| soonest.to_owned())
}

/// Most recent event (temporal ordering): the unique entity whose event
/// falls strictly later than every other event, and a candidate.
///
/// The mirror of [`soonest_deadline`]: an entity's events rank by their
/// latest one, and a tie between two entities means no proof.
fn most_recent_event(facts: &[RelationalFact], candidates: &[&str]) -> Option<String> {
    let mut events: BTreeMap<&str, Vec<Timestamp>> = BTreeMap::new();
    for fact in facts {
        if let RelationalFact::Event { entity, at } = fact {
            events.entry(entity.as_str()).or_default().push(*at);
        }
    }
    let mut ranked: Vec<(&str, Timestamp)> = events
        .into_iter()
        .filter_map(|(entity, times)| times.into_iter().max().map(|at| (entity, at)))
        .collect();
    if ranked.is_empty() {
        return None;
    }
    ranked.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
    let (latest, at) = ranked[0];
    if ranked.len() > 1 && ranked[1].1 == at {
        return None;
    }
    candidates.contains(&latest).then(|| latest.to_owned())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::float_cmp)]

    use opencodifier_core::{BooleanQuestion, Candidate, ChoiceQuestion, State};

    use super::*;
    use crate::classifier::MockClassifier;

    fn choice(candidates: &[&str]) -> ChoiceQuestion {
        ChoiceQuestion::new(
            "q",
            "Which single component?",
            candidates
                .iter()
                .map(|name| Candidate::new((*name).to_owned(), format!("component {name}")))
                .collect::<Result<Vec<_>, _>>()
                .unwrap(),
        )
        .unwrap()
    }

    fn decide(solver: &RelationalSolver, text: &str, candidates: &[&str]) -> Distribution {
        solver
            .decide(&State::from_text(text), &DecisionQuestion::Choice(choice(candidates)))
            .unwrap()
    }

    #[test]
    fn proves_the_root_cause_of_a_dependency_chain() {
        let solver = RelationalSolver::lexical();
        let text = "gateway depends on auth. billing depends on gateway. \
                    auth is failing. catalog is failing.";
        let distribution = decide(&solver, text, &["auth", "billing", "catalog", "dispatch"]);
        assert_eq!(distribution.top().key, "auth");
        assert_eq!(distribution.top().probability, 1.0);
        assert_eq!(distribution.entries().len(), 4, "every candidate stays in the distribution");
    }

    #[test]
    fn proves_the_healthiest_region_by_count() {
        let solver = RelationalSolver::lexical();
        let text = "north: healthy, healthy, degraded. south: healthy, down, down. \
                    east: down, down, degraded. west: degraded, degraded, down.";
        let distribution = decide(&solver, text, &["north", "south", "east", "west"]);
        assert_eq!(distribution.top().key, "north");
        assert_eq!(distribution.top().probability, 1.0);
    }

    #[test]
    fn proves_the_first_component_to_restore() {
        let solver = RelationalSolver::lexical();
        let text = "index comes back online only after feed. \
                    feed comes back online only after auth. \
                    export comes back online only after auth.";
        let distribution = decide(&solver, text, &["auth", "feed", "index", "export"]);
        assert_eq!(distribution.top().key, "auth");
        assert_eq!(distribution.top().probability, 1.0);
    }

    #[test]
    fn delegates_untouched_when_nothing_is_provable() {
        let inner = Arc::new(MockClassifier::new("mock/test"));
        let solver = RelationalSolver::new(inner.clone());
        let text = "Refactor the parser and add tests. The parser module is 400 lines.";
        let question = DecisionQuestion::Choice(choice(&["a", "b"]));
        let state = State::from_text(text);
        assert_eq!(
            solver.decide(&state, &question).unwrap(),
            inner.decide(&state, &question).unwrap()
        );
    }

    #[test]
    fn delegates_when_the_global_proof_is_outside_the_candidates() {
        let solver = RelationalSolver::lexical();
        let text = "gateway depends on auth. billing depends on gateway. \
                    auth is failing. catalog is failing.";
        // auth is the proven root cause but is not offered: no
        // second-best guess.
        let distribution = decide(&solver, text, &["billing", "gateway", "catalog"]);
        assert!(distribution.top().probability < 1.0, "must delegate, not prove");
    }

    #[test]
    fn abstains_when_two_root_causes_qualify() {
        let solver = RelationalSolver::lexical();
        let text = "b depends on a. c depends on d. a is failing. d is failing.";
        // a and d are both failing with dependents and no failing cause.
        let distribution = decide(&solver, text, &["a", "b", "c", "d"]);
        assert!(distribution.top().probability < 1.0);
    }

    #[test]
    fn abstains_when_the_healthiest_is_a_tie() {
        let solver = RelationalSolver::lexical();
        let text = "north: healthy, healthy, down. south: healthy, healthy, down.";
        let distribution = decide(&solver, text, &["north", "south"]);
        assert!(distribution.top().probability < 1.0);
    }

    #[test]
    fn abstains_when_a_non_candidate_would_win() {
        let solver = RelationalSolver::lexical();
        let text = "north: healthy, healthy, healthy. south: healthy, down.";
        // north wins globally but is not on the ballot.
        let distribution = decide(&solver, text, &["south", "east"]);
        assert!(distribution.top().probability < 1.0);
    }

    #[test]
    fn disagreeing_operators_decline() {
        let solver = RelationalSolver::lexical();
        // healthiest proves "a" (2 healthy vs 1); first_restored proves
        // "b" (a waits on b, b gates something and waits for nothing).
        // Two different proofs: no answer.
        let text = "a comes back online only after b. a: healthy, healthy. b: healthy. c: down.";
        let distribution = decide(&solver, text, &["a", "b", "c"]);
        assert!(distribution.top().probability < 1.0, "conflicting proofs must delegate");
    }

    #[test]
    fn agreeing_operators_answer() {
        let solver = RelationalSolver::lexical();
        // root_cause and first_restored both prove "auth"; healthiest has
        // no healthy reports and abstains.
        let text = "gateway depends on auth. auth is failing. \
                    gateway comes back online only after auth.";
        let distribution = decide(&solver, text, &["auth", "gateway", "billing"]);
        assert_eq!(distribution.top().key, "auth");
        assert_eq!(distribution.top().probability, 1.0);
    }

    #[test]
    fn boolean_and_score_questions_delegate() {
        let inner = Arc::new(MockClassifier::new("mock/test"));
        let solver = RelationalSolver::new(inner.clone());
        let state = State::from_text("auth is healthy.");
        let boolean =
            DecisionQuestion::Boolean(BooleanQuestion::new("b", "Is auth healthy?").unwrap());
        assert_eq!(
            solver.decide(&state, &boolean).unwrap(),
            inner.decide(&state, &boolean).unwrap()
        );
    }

    #[test]
    fn model_id_composes_inner_and_solver() {
        let solver = RelationalSolver::lexical();
        assert!(solver.model_id().starts_with("relational-v2|"));
        assert!(solver.model_id().ends_with(LexicalClassifier::new().model_id()));
        let other = RelationalSolver::new(Arc::new(MockClassifier::new("mock/x")));
        assert_ne!(solver.model_id(), other.model_id(), "inner swaps must change the cache key");
    }

    #[test]
    fn repeated_decisions_are_bit_identical() {
        let solver = RelationalSolver::lexical();
        let text = "gateway depends on auth. billing depends on gateway. \
                    auth is failing. catalog is failing.";
        let one = decide(&solver, text, &["auth", "billing", "catalog", "dispatch"]);
        let two = decide(&solver, text, &["auth", "billing", "catalog", "dispatch"]);
        assert_eq!(one, two);
    }

    #[test]
    fn the_root_cause_walks_transitive_dependencies() {
        let solver = RelationalSolver::lexical();
        // A three-hop chain: the proof has to follow `app -> db -> net` to
        // the bottom before it can say that nothing *below* `app` is also
        // failing. Only then is `app` the root cause.
        let deep = "web depends on app. app depends on db. db depends on net. app is failing.";
        let distribution = decide(&solver, deep, &["web", "app", "db", "net"]);
        assert_eq!(distribution.top().key, "app");
        assert_eq!(distribution.top().probability, 1.0);

        // The same walk in the other direction: a failing node whose
        // transitive dependencies hold another failing node is a symptom,
        // not a cause, so the deeper failure wins.
        let symptom = "web depends on app. app depends on db. app is failing. db is failing.";
        let distribution = decide(&solver, symptom, &["web", "app", "db"]);
        assert_eq!(distribution.top().key, "db");
        assert_eq!(distribution.top().probability, 1.0);
    }

    #[test]
    fn single_entity_health_reports_count_towards_the_healthiest() {
        let solver = RelationalSolver::lexical();
        // One stated status is as much evidence as a group report: `north`
        // has one healthy report against two entities with none.
        let text = "north is healthy. south: down, down. east: degraded, degraded.";
        let distribution = decide(&solver, text, &["north", "south", "east"]);
        assert_eq!(distribution.top().key, "north");
        assert_eq!(distribution.top().probability, 1.0);

        // Both forms aggregate for the same entity instead of competing.
        let combined = "north is healthy. north: healthy, down. south: down, down.";
        let distribution = decide(&solver, combined, &["north", "south"]);
        assert_eq!(distribution.top().key, "north");
        assert_eq!(distribution.top().probability, 1.0);
    }

    #[test]
    fn proves_the_soonest_deadline() {
        let solver = RelationalSolver::lexical();
        let text = "invoice is due by 2026-03-01. contract is due by 2026-01-15. \
                    payroll is due by 2026-06-30.";
        let distribution = decide(&solver, text, &["invoice", "contract", "payroll"]);
        assert_eq!(distribution.top().key, "contract");
        assert_eq!(distribution.top().probability, 1.0);
    }

    #[test]
    fn proves_the_most_recent_event() {
        let solver = RelationalSolver::lexical();
        let text = "deploy completed on 2026-02-01. rollback completed on 2026-03-11. \
                    audit completed on 2026-01-05.";
        let distribution = decide(&solver, text, &["deploy", "rollback", "audit"]);
        assert_eq!(distribution.top().key, "rollback");
        assert_eq!(distribution.top().probability, 1.0);
    }

    #[test]
    fn an_entity_ranks_by_its_own_earliest_deadline() {
        let solver = RelationalSolver::lexical();
        // Two deadlines on one entity: the sooner one is the one that
        // binds, and a later duplicate does not make it less urgent.
        let text = "invoice is due by 2026-03-01. invoice is due by 2026-05-01. \
                    contract is due by 2026-04-01.";
        let distribution = decide(&solver, text, &["invoice", "contract"]);
        assert_eq!(distribution.top().key, "invoice");
        assert_eq!(distribution.top().probability, 1.0);
    }

    #[test]
    fn abstains_when_two_deadlines_tie() {
        let solver = RelationalSolver::lexical();
        let text = "invoice is due by 2026-03-01. contract is due by 2026-03-01.";
        let distribution = decide(&solver, text, &["invoice", "contract"]);
        assert!(distribution.top().probability < 1.0, "a tie is undecidable: no proof");
    }

    #[test]
    fn abstains_when_the_soonest_deadline_is_not_a_candidate() {
        let solver = RelationalSolver::lexical();
        let text = "invoice is due by 2026-03-01. contract is due by 2026-04-01.";
        let distribution = decide(&solver, text, &["contract", "payroll"]);
        assert!(distribution.top().probability < 1.0, "must delegate, not prove a second-best");
    }

    #[test]
    fn a_deadline_and_an_event_do_not_both_prove() {
        let solver = RelationalSolver::lexical();
        // Two temporal operators fire and disagree, so the solver has no
        // proof: it delegates rather than picking a direction.
        let text = "invoice is due by 2026-03-01. audit completed on 2026-05-01.";
        let distribution = decide(&solver, text, &["invoice", "audit"]);
        assert!(distribution.top().probability < 1.0, "conflicting temporal proofs must delegate");
    }

    #[test]
    fn the_solver_decides_where_bare_lexical_only_orders() {
        // The regression this module exists for: on relational state text
        // the wrapped stack commits to the proven answer; bare BM25 only
        // produces a soft ordering (no candidate reaches certainty).
        let text = "gateway depends on auth. billing depends on gateway. \
                    auth is failing. catalog is failing.";
        let question =
            DecisionQuestion::Choice(choice(&["auth", "billing", "catalog", "dispatch"]));
        let state = State::from_text(text);
        let bare = LexicalClassifier::new().decide(&state, &question).unwrap();
        let wrapped = RelationalSolver::lexical().decide(&state, &question).unwrap();
        assert!(bare.top().probability < 1.0);
        assert_eq!(wrapped.top().key, "auth");
        assert_eq!(wrapped.top().probability, 1.0);
    }

    fn horn_choice(text: &str, candidates: &[&str]) -> ChoiceQuestion {
        ChoiceQuestion::new(
            "q",
            text,
            candidates
                .iter()
                .map(|name| Candidate::new((*name).to_owned(), (*name).to_owned()))
                .collect::<Result<Vec<_>, _>>()
                .unwrap(),
        )
        .unwrap()
    }

    fn horn_decide(solver: &RelationalSolver, text: &str, candidates: &[&str]) -> Distribution {
        let question = horn_choice("Does a imply c?", candidates);
        solver.decide(&State::from_text(text), &DecisionQuestion::Choice(question)).unwrap()
    }

    #[test]
    fn proves_horn_implication_through_the_verifier() {
        let solver = RelationalSolver::lexical();
        let text = "a supports b. b supports c. \
                    if a supports b and b supports c then a implies c.";
        let distribution = horn_decide(&solver, text, &["yes", "no"]);
        assert_eq!(distribution.top().key, "yes");
        assert_eq!(distribution.top().probability, 1.0);
    }

    #[test]
    fn proves_explicit_negation_only_without_a_positive_derivation() {
        let solver = RelationalSolver::lexical();
        let text = "a supports b. it is not the case that a implies c.";
        let distribution = horn_decide(&solver, text, &["yes", "no"]);
        assert_eq!(distribution.top().key, "no");
        assert_eq!(distribution.top().probability, 1.0);
    }

    #[test]
    fn horn_conflict_missing_premise_and_out_of_ballot_delegate() {
        let solver = RelationalSolver::lexical();
        let conflict = "a supports b. b supports c. \
                        it is not the case that a implies c. \
                        if a supports b and b supports c then a implies c.";
        assert!(horn_decide(&solver, conflict, &["yes", "no"]).top().probability < 1.0);

        let missing = "a supports b. \
                       if a supports b and b supports c then a implies c.";
        assert!(horn_decide(&solver, missing, &["yes", "no"]).top().probability < 1.0);

        let proved = "a supports b. b supports c. \
                      if a supports b and b supports c then a implies c.";
        // The proved answer is not on the ballot: delegate, never remap.
        assert!(horn_decide(&solver, proved, &["maybe", "no"]).top().probability < 1.0);
    }

    #[test]
    fn horn_cyclic_rules_terminate() {
        let solver = RelationalSolver::lexical();
        let text = "a supports b. \
                    if a supports b then a implies c. \
                    if a implies c then a implies b. \
                    if a implies b then a implies c.";
        let distribution = horn_decide(&solver, text, &["yes", "no"]);
        assert_eq!(distribution.top().key, "yes");
        assert_eq!(distribution.top().probability, 1.0);
    }

    #[test]
    fn horn_hold_invariance_and_flip_sensitivity() {
        let solver = RelationalSolver::lexical();
        let base = "a supports b. b supports c. \
                    if a supports b and b supports c then a implies c.";
        let hold = "b supports c. a supports b. \
                    if a supports b and b supports c then a implies c.";
        let base_dist = horn_decide(&solver, base, &["yes", "no"]);
        let hold_dist = horn_decide(&solver, hold, &["yes", "no"]);
        assert_eq!(base_dist.top().key, hold_dist.top().key);

        let flip = "a supports b. it is not the case that b supports c. \
                    it is not the case that a implies c. \
                    if a supports b and b supports c then a implies c.";
        let flip_dist = horn_decide(&solver, flip, &["yes", "no"]);
        assert_eq!(flip_dist.top().key, "no");
        assert_eq!(flip_dist.top().probability, 1.0);
    }

    fn finite_choice(text: &str, candidates: &[&str]) -> ChoiceQuestion {
        ChoiceQuestion::new(
            "q",
            text,
            candidates
                .iter()
                .map(|name| Candidate::new((*name).to_owned(), (*name).to_owned()))
                .collect::<Result<Vec<_>, _>>()
                .unwrap(),
        )
        .unwrap()
    }

    fn finite_decide(solver: &RelationalSolver, text: &str, candidates: &[&str]) -> Distribution {
        solver
            .decide(
                &State::from_text(text),
                &DecisionQuestion::Choice(finite_choice("What is v0?", candidates)),
            )
            .unwrap()
    }

    #[test]
    fn proves_unique_finite_constraint() {
        let solver = RelationalSolver::lexical();
        let text = "v0 can be red, blue. v0 is one of red, blue. v0 is not blue.";
        let distribution = finite_decide(&solver, text, &["red", "blue"]);
        assert_eq!(distribution.top().key, "red");
        assert_eq!(distribution.top().probability, 1.0);
    }

    #[test]
    fn finite_constraint_abstains_when_not_unique() {
        let solver = RelationalSolver::lexical();
        let ambiguous = "v0 can be red, blue. v0 is one of red, blue.";
        assert!(finite_decide(&solver, ambiguous, &["red", "blue"]).top().probability < 1.0);

        let inconsistent = "v0 can be red, blue. v0 is not red, blue.";
        assert!(finite_decide(&solver, inconsistent, &["red", "blue"]).top().probability < 1.0);

        let out_of_ballot = "v0 can be red, blue. v0 is not blue.";
        assert!(finite_decide(&solver, out_of_ballot, &["green", "blue"]).top().probability < 1.0);

        let conflicting_domains = "v0 can be red. v0 can be blue. v0 is not blue.";
        assert!(
            finite_decide(&solver, conflicting_domains, &["red", "blue"]).top().probability < 1.0
        );
    }

    #[test]
    fn irrelevant_finite_evidence_does_not_change_the_answer() {
        let solver = RelationalSolver::lexical();
        let text = "v0 can be red, blue. v0 is one of red, blue. v0 is not blue. \
                    v1 can be x, y. v1 is not y.";
        let distribution = finite_decide(&solver, text, &["red", "blue"]);
        assert_eq!(distribution.top().key, "red");
        assert_eq!(distribution.top().probability, 1.0);
    }

    fn reach_choice(asked: &str, candidates: &[&str]) -> ChoiceQuestion {
        ChoiceQuestion::new(
            "q",
            asked,
            candidates
                .iter()
                .map(|name| Candidate::new((*name).to_owned(), (*name).to_owned()))
                .collect::<Result<Vec<_>, _>>()
                .unwrap(),
        )
        .unwrap()
    }

    fn reach_decide(
        solver: &RelationalSolver,
        text: &str,
        asked: &str,
        candidates: &[&str],
    ) -> Distribution {
        solver
            .decide(
                &State::from_text(text),
                &DecisionQuestion::Choice(reach_choice(asked, candidates)),
            )
            .unwrap()
    }

    #[test]
    fn proves_reachable_dependency_candidate() {
        let solver = RelationalSolver::lexical();
        let text = "a depends on b. b depends on c. c depends on d.";
        let distribution = reach_decide(
            &solver,
            text,
            "Which component is an upstream dependency of a?",
            &["d", "x", "y"],
        );
        assert_eq!(distribution.top().key, "d");
        assert_eq!(distribution.top().probability, 1.0);
    }

    #[test]
    fn dependency_reachability_handles_direct_edges_and_cycles() {
        let solver = RelationalSolver::lexical();
        let direct = reach_decide(
            &solver,
            "a depends on b.",
            "Which component is an upstream dependency of a?",
            &["b"],
        );
        assert_eq!(direct.top().key, "b");
        assert_eq!(direct.top().probability, 1.0);

        let cycle = reach_decide(
            &solver,
            "a depends on b. b depends on a.",
            "Which component is an upstream dependency of a?",
            &["b"],
        );
        assert_eq!(cycle.top().key, "b");
        assert_eq!(cycle.top().probability, 1.0);
    }

    #[test]
    fn dependency_reachability_delegates_on_tie_no_cue_and_missing_source() {
        let text = "a depends on b. b depends on c. c depends on d.";
        let state = State::from_text(text);
        let tie = reach_choice("Which component is an upstream dependency of a?", &["c", "d"]);
        assert_eq!(relation_reachability(&tie, &state), None);

        let no_cue = reach_choice("Which component is the root cause?", &["d"]);
        assert_eq!(relation_reachability(&no_cue, &state), None);

        let missing_source =
            reach_choice("Which component is an upstream dependency of z?", &["d"]);
        assert_eq!(relation_reachability(&missing_source, &state), None);
    }

    #[test]
    fn dependency_conflict_is_not_accepted() {
        let solver = RelationalSolver::lexical();
        let text = "a depends on b. a does not depend on b. b depends on c.";
        let distribution = reach_decide(
            &solver,
            text,
            "Which component is an upstream dependency of a?",
            &["b", "c"],
        );
        assert!(distribution.top().probability <= 0.5);
    }
}
