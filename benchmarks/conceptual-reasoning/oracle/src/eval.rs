//! Independent reference evaluation for the oracle.
//!
//! The algorithms here are deliberately different in shape from the
//! production engine's whole-state operators: Horn closure is a monotone
//! forward-chaining fixpoint, relation composition is a shortest-path
//! traversal over an explicit adjacency map, and finite constraints are
//! decided by bounded exhaustive enumeration. None of this code calls, wraps
//! or links the production extractor, solver, verifier or scorer.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use serde::{Deserialize, Serialize};

use crate::world::{Atom, Polarity, Query, Scenario, World};

/// How an atom was established.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Proof {
    /// An asserted fact, by evidence id.
    Fact(String),
    /// A Horn rule application over proved premises.
    Rule {
        /// Rule id.
        rule_id: String,
        /// Premises that were proved.
        premises: Vec<Atom>,
    },
}

/// The result of forward chaining.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Derived {
    /// Positively derived atoms with their first proof.
    pub positive: BTreeMap<Atom, Proof>,
    /// Explicitly denied atoms (only stated negatives; never inferred).
    pub negative: BTreeMap<Atom, Proof>,
    /// Atoms both asserted and denied.
    pub conflicts: BTreeSet<Atom>,
}

/// Forward-chains positive facts through the Horn rules to a fixpoint.
///
/// Negation is taken only from explicitly stated negative facts. A rule
/// never concludes a negation, and absence of a premise never creates one.
#[must_use]
pub fn derive(world: &World) -> Derived {
    let mut positive: BTreeMap<Atom, Proof> = BTreeMap::new();
    let mut negative: BTreeMap<Atom, Proof> = BTreeMap::new();
    for fact in &world.facts {
        let target = match fact.polarity {
            Polarity::Positive => &mut positive,
            Polarity::Negative => &mut negative,
        };
        target
            .entry(fact.atom.clone())
            .or_insert_with(|| Proof::Fact(fact.id.clone()));
    }

    // Monotone fixpoint over a finite atom universe: every iteration either
    // adds an atom or stops. The cap is a defensive bound, not a budget.
    let cap = world.facts.len() + world.rules.len() * 4 + 16;
    for _ in 0..cap {
        let mut changed = false;
        for rule in &world.rules {
            if positive.contains_key(&rule.conclusion) {
                continue;
            }
            if rule.premises.iter().all(|p| positive.contains_key(p)) {
                positive.insert(
                    rule.conclusion.clone(),
                    Proof::Rule {
                        rule_id: rule.id.clone(),
                        premises: rule.premises.clone(),
                    },
                );
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }

    let conflicts = positive
        .keys()
        .filter(|atom| negative.contains_key(*atom))
        .cloned()
        .collect();
    Derived {
        positive,
        negative,
        conflicts,
    }
}

/// Reachability under one predicate.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Reachability {
    /// Proven pairs with a shortest witness path (inclusive endpoints).
    pub paths: BTreeMap<(String, String), Vec<String>>,
    /// Pairs reachable only when a contradicted edge is used.
    pub conflicted: BTreeSet<(String, String)>,
}

/// Computes proven and conflicted reachability for `predicate`.
///
/// An edge stated both positively and negatively is contradicted: it is
/// excluded from the proven graph. If excluding it disconnects a pair that
/// the positive graph otherwise connects, that pair is `conflicted` rather
/// than silently unknown.
#[must_use]
pub fn reachability(world: &World, predicate: &str) -> Reachability {
    let mut positive: BTreeSet<(String, String)> = BTreeSet::new();
    let mut negative: BTreeSet<(String, String)> = BTreeSet::new();
    for fact in &world.facts {
        if fact.atom.predicate != predicate {
            continue;
        }
        let pair = (fact.atom.subject.clone(), fact.atom.object.clone());
        match fact.polarity {
            Polarity::Positive => {
                positive.insert(pair);
            }
            Polarity::Negative => {
                negative.insert(pair);
            }
        }
    }

    let proven_edges: BTreeSet<(String, String)> =
        positive.difference(&negative).cloned().collect();
    let all_edges: BTreeSet<(String, String)> = positive.union(&negative).cloned().collect();

    let transitive = world.is_transitive(predicate);
    let mut out = Reachability::default();
    for source in &world.entities {
        let proven = bfs(source, &proven_edges, transitive);
        let wider = bfs(source, &all_edges, transitive);
        for (target, path) in proven {
            out.paths.insert((source.clone(), target), path);
        }
        for target in wider.keys() {
            if !out.paths.contains_key(&(source.clone(), target.clone())) {
                out.conflicted.insert((source.clone(), target.clone()));
            }
        }
    }
    out
}

/// Breadth-first traversal from `source`, returning shortest paths keyed by
/// target. With `transitive = false` only direct edges are taken.
fn bfs(
    source: &str,
    edges: &BTreeSet<(String, String)>,
    transitive: bool,
) -> BTreeMap<String, Vec<String>> {
    let mut adjacency: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for (a, b) in edges {
        adjacency.entry(a.as_str()).or_default().insert(b.as_str());
    }
    let mut seen: BTreeSet<&str> = BTreeSet::new();
    let mut out = BTreeMap::new();
    let mut queue: VecDeque<Vec<&str>> = VecDeque::new();
    queue.push_back(vec![source]);
    while let Some(path) = queue.pop_front() {
        let tail = *path.last().expect("path is never empty");
        let neighbours: Vec<&str> = adjacency
            .get(tail)
            .map(|set| set.iter().copied().collect())
            .unwrap_or_default();
        for next in neighbours {
            if next == source || seen.contains(next) {
                continue;
            }
            seen.insert(next);
            let mut extended = path.clone();
            extended.push(next);
            out.insert(
                next.to_string(),
                extended.iter().map(|s| (*s).to_string()).collect(),
            );
            if transitive {
                queue.push_back(extended);
            }
        }
    }
    out
}

/// Every assignment satisfying the finite-domain constraints, in
/// deterministic lexicographic order over the sorted variable names.
#[must_use]
pub fn solutions(world: &World) -> Vec<BTreeMap<String, String>> {
    let vars: Vec<(&String, &Vec<String>)> = world.variables.iter().collect();
    let mut out = Vec::new();
    let mut current = BTreeMap::new();
    enumerate(&vars, 0, world, &mut current, &mut out);
    out
}

fn enumerate(
    vars: &[(&String, &Vec<String>)],
    index: usize,
    world: &World,
    current: &mut BTreeMap<String, String>,
    out: &mut Vec<BTreeMap<String, String>>,
) {
    if index == vars.len() {
        if world.constraints.iter().all(|c| satisfied(c, current)) {
            out.push(current.clone());
        }
        return;
    }
    let (name, domain) = vars[index];
    for value in domain {
        current.insert((*name).clone(), value.clone());
        enumerate(vars, index + 1, world, current, out);
    }
    current.remove(name);
}

fn satisfied(constraint: &crate::world::Constraint, assignment: &BTreeMap<String, String>) -> bool {
    use crate::world::Constraint;
    match constraint {
        Constraint::Allowed { var, values } => assignment
            .get(var)
            .is_some_and(|v| values.contains(v)),
        Constraint::Forbidden { var, values } => assignment
            .get(var)
            .is_some_and(|v| !values.contains(v)),
        Constraint::NotEqual { a, b } => assignment.get(a) != assignment.get(b),
        Constraint::Requires {
            if_var,
            if_value,
            then_var,
            then_value,
        } => assignment.get(if_var) != Some(if_value) || assignment.get(then_var) == Some(then_value),
    }
}

/// A witness supporting a proven answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Witness {
    /// A path in a declared-transitive relation.
    Path {
        /// Predicate followed.
        predicate: String,
        /// Nodes from source to target, inclusive.
        nodes: Vec<String>,
    },
    /// A Horn derivation.
    Derivation {
        /// Rule ids used, in application order.
        rule_ids: Vec<String>,
        /// Evidence fact ids of the leaves.
        fact_ids: Vec<String>,
    },
    /// A unique finite-domain assignment.
    Assignment {
        /// The satisfying assignment.
        values: BTreeMap<String, String>,
    },
}

/// The oracle's typed outcome for a scenario.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum Outcome {
    /// Exactly one answer is proved.
    Proven {
        /// The proved candidate id.
        answer: String,
    },
    /// Several candidates are equally supported.
    Tie {
        /// The tied candidate ids.
        answers: Vec<String>,
    },
    /// Not enough evidence to decide.
    Unknown,
    /// Positive and negative evidence disagree.
    Conflict {
        /// The conflicted atom.
        atom: Atom,
    },
    /// The finite constraints have no solution.
    Inconsistent,
}

impl Outcome {
    /// The proved answer, when decisive.
    #[must_use]
    pub fn answer(&self) -> Option<&str> {
        match self {
            Self::Proven { answer } => Some(answer),
            _ => None,
        }
    }

    /// Whether the outcome is a proof.
    #[must_use]
    pub fn is_proven(&self) -> bool {
        matches!(self, Self::Proven { .. })
    }

    /// Stable label for manifests.
    #[must_use]
    pub fn label(&self) -> &'static str {
        match self {
            Self::Proven { .. } => "proven",
            Self::Tie { .. } => "tie",
            Self::Unknown => "unknown",
            Self::Conflict { .. } => "conflict",
            Self::Inconsistent => "inconsistent",
        }
    }
}

/// An outcome plus the witness that supports it (absent for non-proofs).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Expected {
    /// The typed outcome.
    pub outcome: Outcome,
    /// Supporting witness, if any.
    pub witness: Option<Witness>,
}

/// Evaluates a scenario against the latent world.
#[must_use]
pub fn evaluate(scenario: &Scenario) -> Expected {
    let world = &scenario.world;
    let candidates = scenario.question.candidate_ids();
    match &scenario.question.query {
        Query::Reachable { predicate, source } => {
            let reach = reachability(world, predicate);
            let proven: Vec<(&String, &Vec<String>)> = candidates
                .iter()
                .filter_map(|c| reach.paths.get(&(source.clone(), c.clone())).map(|p| (c, p)))
                .collect();
            match proven.len() {
                1 => {
                    let (answer, path) = proven[0];
                    Expected {
                        outcome: Outcome::Proven {
                            answer: answer.clone(),
                        },
                        witness: Some(Witness::Path {
                            predicate: predicate.clone(),
                            nodes: path.clone(),
                        }),
                    }
                }
                0 => {
                    if let Some(c) = candidates
                        .iter()
                        .find(|c| reach.conflicted.contains(&(source.clone(), (*c).clone())))
                    {
                        Expected {
                            outcome: Outcome::Conflict {
                                atom: Atom::new(source, predicate, c),
                            },
                            witness: None,
                        }
                    } else {
                        Expected {
                            outcome: Outcome::Unknown,
                            witness: None,
                        }
                    }
                }
                _ => Expected {
                    outcome: Outcome::Tie {
                        answers: proven.into_iter().map(|(c, _)| c.clone()).collect(),
                    },
                    witness: None,
                },
            }
        }
        Query::Atom {
            subject,
            predicate,
            object,
        } => {
            let atom = Atom::new(subject, predicate, object);
            let derived = derive(world);
            if derived.conflicts.contains(&atom) {
                return Expected {
                    outcome: Outcome::Conflict { atom },
                    witness: None,
                };
            }
            let proof = derived
                .positive
                .get(&atom)
                .or_else(|| derived.negative.get(&atom));
            if let Some(proof) = proof {
                let answer = if derived.positive.contains_key(&atom) {
                    "yes"
                } else {
                    "no"
                };
                if !candidates.iter().any(|c| c == answer) {
                    return Expected {
                        outcome: Outcome::Unknown,
                        witness: None,
                    };
                }
                let mut rule_ids = Vec::new();
                let mut fact_ids = Vec::new();
                collect(proof, &derived, &mut rule_ids, &mut fact_ids);
                return Expected {
                    outcome: Outcome::Proven {
                        answer: answer.to_string(),
                    },
                    witness: Some(Witness::Derivation { rule_ids, fact_ids }),
                };
            }
            // Explicit closed world is the only way absence proves a negative.
            if world.is_closed_world(predicate) && candidates.iter().any(|c| c == "no") {
                return Expected {
                    outcome: Outcome::Proven {
                        answer: "no".to_string(),
                    },
                    witness: None,
                };
            }
            Expected {
                outcome: Outcome::Unknown,
                witness: None,
            }
        }
        Query::ConstraintValue { variable } => {
            let all = solutions(world);
            if all.is_empty() {
                return Expected {
                    outcome: Outcome::Inconsistent,
                    witness: None,
                };
            }
            let values: BTreeSet<String> = all
                .iter()
                .filter_map(|assignment| assignment.get(variable).cloned())
                .collect();
            if values.len() == 1 {
                let value = values.into_iter().next().expect("one value");
                if candidates.iter().any(|c| c == &value) {
                    Expected {
                        outcome: Outcome::Proven {
                            answer: value,
                        },
                        witness: Some(Witness::Assignment {
                            values: all[0].clone(),
                        }),
                    }
                } else {
                    Expected {
                        outcome: Outcome::Unknown,
                        witness: None,
                    }
                }
            } else {
                let tied: Vec<String> = values
                    .into_iter()
                    .filter(|v| candidates.iter().any(|c| c == v))
                    .collect();
                if tied.is_empty() {
                    Expected {
                        outcome: Outcome::Unknown,
                        witness: None,
                    }
                } else {
                    Expected {
                        outcome: Outcome::Tie { answers: tied },
                        witness: None,
                    }
                }
            }
        }
    }
}

fn collect(
    proof: &Proof,
    derived: &Derived,
    rule_ids: &mut Vec<String>,
    fact_ids: &mut Vec<String>,
) {
    match proof {
        Proof::Fact(id) => fact_ids.push(id.clone()),
        Proof::Rule { rule_id, premises } => {
            rule_ids.push(rule_id.clone());
            for premise in premises {
                if let Some(child) = derived.positive.get(premise) {
                    collect(child, derived, rule_ids, fact_ids);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::{
        Candidate, Constraint, Fact, HornRule, Polarity, Question, RelationDecl,
    };

    fn fact(id: &str, s: &str, p: &str, o: &str, polarity: Polarity) -> Fact {
        Fact {
            id: id.into(),
            atom: Atom::new(s, p, o),
            polarity,
        }
    }

    fn world(facts: Vec<Fact>) -> World {
        let mut w = World::new();
        w.entities = ["a", "b", "c", "d"].iter().map(|s| (*s).to_string()).collect();
        w.relations.push(RelationDecl {
            predicate: "depends_on".into(),
            transitive: true,
        });
        w.facts = facts;
        w.renumber_facts();
        w
    }

    fn scenario(world: World, query: Query, candidates: &[&str]) -> Scenario {
        Scenario {
            world,
            question: Question {
                text: "q".into(),
                query,
                candidates: candidates
                    .iter()
                    .map(|c| Candidate {
                        id: (*c).to_string(),
                        description: None,
                    })
                    .collect(),
            },
        }
    }

    #[test]
    fn relation_composition_is_transitive_when_declared() {
        let w = world(vec![
            fact("", "a", "depends_on", "b", Polarity::Positive),
            fact("", "b", "depends_on", "c", Polarity::Positive),
            fact("", "c", "depends_on", "d", Polarity::Positive),
        ]);
        let s = scenario(
            w,
            Query::Reachable {
                predicate: "depends_on".into(),
                source: "a".into(),
            },
            &["d"],
        );
        let e = evaluate(&s);
        assert_eq!(
            e.outcome,
            Outcome::Proven {
                answer: "d".into()
            }
        );
        assert_eq!(
            e.witness,
            Some(Witness::Path {
                predicate: "depends_on".into(),
                nodes: vec!["a".into(), "b".into(), "c".into(), "d".into()]
            })
        );
    }

    #[test]
    fn undeclared_relation_does_not_compose() {
        let mut w = world(vec![
            fact("", "a", "depends_on", "b", Polarity::Positive),
            fact("", "b", "depends_on", "c", Polarity::Positive),
        ]);
        w.relations.clear();
        let s = scenario(
            w,
            Query::Reachable {
                predicate: "depends_on".into(),
                source: "a".into(),
            },
            &["c"],
        );
        assert_eq!(evaluate(&s).outcome, Outcome::Unknown);
    }

    #[test]
    fn cycles_terminate_and_do_not_prove_source_reachable() {
        let w = world(vec![
            fact("", "a", "depends_on", "b", Polarity::Positive),
            fact("", "b", "depends_on", "a", Polarity::Positive),
        ]);
        let s = scenario(
            w,
            Query::Reachable {
                predicate: "depends_on".into(),
                source: "a".into(),
            },
            &["a", "b"],
        );
        assert_eq!(
            evaluate(&s).outcome,
            Outcome::Proven {
                answer: "b".into()
            }
        );
    }

    #[test]
    fn duplicate_facts_are_idempotent() {
        let w = world(vec![
            fact("", "a", "depends_on", "b", Polarity::Positive),
            fact("", "a", "depends_on", "b", Polarity::Positive),
        ]);
        let s = scenario(
            w,
            Query::Reachable {
                predicate: "depends_on".into(),
                source: "a".into(),
            },
            &["b"],
        );
        assert!(evaluate(&s).outcome.is_proven());
    }

    #[test]
    fn contradicted_edge_is_reported_as_conflict() {
        let w = world(vec![
            fact("", "a", "depends_on", "b", Polarity::Positive),
            fact("", "a", "depends_on", "b", Polarity::Negative),
        ]);
        let s = scenario(
            w,
            Query::Reachable {
                predicate: "depends_on".into(),
                source: "a".into(),
            },
            &["b"],
        );
        assert!(matches!(
            evaluate(&s).outcome,
            Outcome::Conflict { .. }
        ));
    }

    #[test]
    fn two_reachable_candidates_tie() {
        let w = world(vec![
            fact("", "a", "depends_on", "b", Polarity::Positive),
            fact("", "a", "depends_on", "c", Polarity::Positive),
        ]);
        let s = scenario(
            w,
            Query::Reachable {
                predicate: "depends_on".into(),
                source: "a".into(),
            },
            &["b", "c"],
        );
        assert_eq!(
            evaluate(&s).outcome,
            Outcome::Tie {
                answers: vec!["b".into(), "c".into()]
            }
        );
    }

    #[test]
    fn horn_chain_derives_and_missing_premise_is_unknown() {
        let mut w = world(vec![
            fact("", "a", "supports", "b", Polarity::Positive),
            fact("", "b", "supports", "c", Polarity::Positive),
        ]);
        w.rules.push(HornRule {
            id: "r0".into(),
            premises: vec![Atom::new("a", "supports", "b"), Atom::new("b", "supports", "c")],
            conclusion: Atom::new("a", "implies", "c"),
        });
        let q = Query::Atom {
            subject: "a".into(),
            predicate: "implies".into(),
            object: "c".into(),
        };
        let proved = evaluate(&scenario(w.clone(), q.clone(), &["yes", "no"]));
        assert_eq!(
            proved.outcome,
            Outcome::Proven {
                answer: "yes".into()
            }
        );
        w.facts.pop();
        assert_eq!(
            evaluate(&scenario(w, q, &["yes", "no"])).outcome,
            Outcome::Unknown
        );
    }

    #[test]
    fn absence_does_not_imply_negation_without_closed_world() {
        let w = world(vec![]);
        let q = Query::Atom {
            subject: "a".into(),
            predicate: "supports".into(),
            object: "b".into(),
        };
        assert_eq!(
            evaluate(&scenario(w.clone(), q.clone(), &["yes", "no"])).outcome,
            Outcome::Unknown
        );
        let mut closed = w;
        closed.closed_world.push("supports".into());
        assert_eq!(
            evaluate(&scenario(closed, q, &["yes", "no"])).outcome,
            Outcome::Proven {
                answer: "no".into()
            }
        );
    }

    #[test]
    fn no_contraposition() {
        let mut w = world(vec![fact("", "b", "supports", "c", Polarity::Negative)]);
        w.rules.push(HornRule {
            id: "r0".into(),
            premises: vec![Atom::new("a", "supports", "b")],
            conclusion: Atom::new("b", "supports", "c"),
        });
        let q = Query::Atom {
            subject: "a".into(),
            predicate: "supports".into(),
            object: "b".into(),
        };
        // Not(b supports c) and a->b does not derive Not(a supports b).
        assert_eq!(
            evaluate(&scenario(w, q, &["yes", "no"])).outcome,
            Outcome::Unknown
        );
    }

    #[test]
    fn explicit_negative_and_positive_conflict() {
        let mut w = world(vec![
            fact("", "a", "supports", "b", Polarity::Positive),
            fact("", "a", "supports", "b", Polarity::Negative),
        ]);
        w.entities.push("b".into());
        let q = Query::Atom {
            subject: "a".into(),
            predicate: "supports".into(),
            object: "b".into(),
        };
        assert!(matches!(
            evaluate(&scenario(w, q, &["yes", "no"])).outcome,
            Outcome::Conflict { .. }
        ));
    }

    fn finite_world(constraints: Vec<Constraint>) -> World {
        let mut w = World::new();
        w.entities = vec!["x".into()];
        for (name, domain) in [
            ("v0", vec!["red", "blue"]),
            ("v1", vec!["1", "2"]),
        ] {
            w.variables
                .insert(name.into(), domain.iter().map(|s| (*s).to_string()).collect());
        }
        w.constraints = constraints;
        w
    }

    fn constraint_query() -> Query {
        Query::ConstraintValue {
            variable: "v0".into(),
        }
    }

    #[test]
    fn unique_constraint_solution_is_proven() {
        let w = finite_world(vec![Constraint::NotEqual {
            a: "v0".into(),
            b: "v1".into(),
        }, Constraint::Allowed {
            var: "v0".into(),
            values: vec!["red".into()],
        }]);
        let e = evaluate(&scenario(w, constraint_query(), &["red", "blue"]));
        assert_eq!(
            e.outcome,
            Outcome::Proven {
                answer: "red".into()
            }
        );
        assert!(matches!(e.witness, Some(Witness::Assignment { .. })));
    }

    #[test]
    fn underdetermined_constraint_ties() {
        let w = finite_world(vec![Constraint::NotEqual {
            a: "v0".into(),
            b: "v1".into(),
        }]);
        assert!(matches!(
            evaluate(&scenario(w, constraint_query(), &["red", "blue"])).outcome,
            Outcome::Tie { .. }
        ));
    }

    #[test]
    fn unsat_constraint_is_inconsistent() {
        let w = finite_world(vec![
            Constraint::Allowed {
                var: "v0".into(),
                values: vec!["red".into()],
            },
            Constraint::Forbidden {
                var: "v0".into(),
                values: vec!["red".into()],
            },
        ]);
        assert_eq!(
            evaluate(&scenario(w, constraint_query(), &["red", "blue"])).outcome,
            Outcome::Inconsistent
        );
    }

    #[test]
    fn requires_constraint_narrows() {
        let w = finite_world(vec![Constraint::Requires {
            if_var: "v0".into(),
            if_value: "red".into(),
            then_var: "v1".into(),
            then_value: "1".into(),
        }]);
        // v0=blue leaves v1 free, so v0 still has two values: tie.
        assert!(matches!(
            evaluate(&scenario(w.clone(), constraint_query(), &["red", "blue"])).outcome,
            Outcome::Tie { .. }
        ));
        // Forbid blue: only red remains, which forces v1=1 -> unique.
        let mut w = w;
        w.constraints.push(Constraint::Forbidden {
            var: "v0".into(),
            values: vec!["blue".into()],
        });
        assert_eq!(
            evaluate(&scenario(w, constraint_query(), &["red", "blue"])).outcome,
            Outcome::Proven {
                answer: "red".into()
            }
        );
    }
}
