//! Latent-world schema and semantics for the conceptual-reasoning oracle.
//!
//! The oracle owns its types. Nothing here is imported from, or convertible
//! by a shared implementation into, `opencodifier-core` or
//! `opencodifier-engine`: the benchmark labels must not depend on the system
//! under test.
//!
//! # Semantics (pilot scope)
//!
//! * Entities are opaque names. Relations are declared per predicate with
//!   explicit properties; **transitivity is never assumed** and only applies
//!   where [`RelationDecl::transitive`] says so.
//! * Facts carry an explicit [`Polarity`]. Absence of a fact is **unknown**,
//!   not false, unless the predicate is named in [`World::closed_world`].
//! * Horn rules are positive-premise implications with a positive
//!   conclusion. Negation is never inferred from absence, and contraposition
//!   is never applied.
//! * Finite constraints are bounded: at most [`MAX_VARIABLES`] variables,
//!   each with a domain of at most [`MAX_DOMAIN`] values.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Maximum number of finite-domain variables in a world.
pub const MAX_VARIABLES: usize = 8;
/// Maximum domain size of a finite-domain variable.
pub const MAX_DOMAIN: usize = 4;

/// Whether a fact asserts or denies an atom.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Polarity {
    /// The atom holds.
    Positive,
    /// The atom is explicitly denied.
    Negative,
}

/// A ground relational atom `subject predicate object`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Atom {
    /// Subject entity.
    pub subject: String,
    /// Relation name.
    pub predicate: String,
    /// Object entity.
    pub object: String,
}

impl Atom {
    /// Builds an atom.
    #[must_use]
    pub fn new(subject: impl Into<String>, predicate: impl Into<String>, object: impl Into<String>) -> Self {
        Self {
            subject: subject.into(),
            predicate: predicate.into(),
            object: object.into(),
        }
    }

    /// A stable human-readable rendering, used in manifests and messages.
    #[must_use]
    pub fn display(&self) -> String {
        format!("{} {} {}", self.subject, self.predicate, self.object)
    }
}

/// One stated fact with a stable evidence id.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fact {
    /// Stable evidence id (`f0`, `f1`, ... in world order).
    pub id: String,
    /// The stated atom.
    pub atom: Atom,
    /// Whether the atom is asserted or denied.
    pub polarity: Polarity,
}

/// Declared properties of a relation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RelationDecl {
    /// Relation name.
    pub predicate: String,
    /// Whether this relation composes transitively in this world.
    pub transitive: bool,
}

/// A positive Horn rule: `premises` imply `conclusion`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HornRule {
    /// Stable rule id.
    pub id: String,
    /// Positive premise atoms.
    pub premises: Vec<Atom>,
    /// Positive conclusion atom.
    pub conclusion: Atom,
}

/// A finite-domain constraint.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Constraint {
    /// The variable may only take one of these values.
    Allowed {
        /// Variable name.
        var: String,
        /// Permitted values.
        values: Vec<String>,
    },
    /// The variable may not take any of these values.
    Forbidden {
        /// Variable name.
        var: String,
        /// Excluded values.
        values: Vec<String>,
    },
    /// Two variables must differ.
    NotEqual {
        /// First variable.
        a: String,
        /// Second variable.
        b: String,
    },
    /// If `if_var` takes `if_value`, then `then_var` must take `then_value`.
    Requires {
        /// Antecedent variable.
        if_var: String,
        /// Antecedent value.
        if_value: String,
        /// Consequent variable.
        then_var: String,
        /// Required consequent value.
        then_value: String,
    },
}

/// A latent world: entities, typed facts, rules, constraints and the
/// closed-world scope.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct World {
    /// Every entity name mentioned.
    pub entities: Vec<String>,
    /// Declared relation properties.
    pub relations: Vec<RelationDecl>,
    /// Stated facts, in text order.
    pub facts: Vec<Fact>,
    /// Horn rules.
    pub rules: Vec<HornRule>,
    /// Finite-domain variables and their domains.
    pub variables: BTreeMap<String, Vec<String>>,
    /// Finite-domain constraints.
    pub constraints: Vec<Constraint>,
    /// Predicates whose listed facts are complete (explicit closed world).
    pub closed_world: Vec<String>,
}

impl World {
    /// An empty world.
    #[must_use]
    pub fn new() -> Self {
        Self {
            entities: Vec::new(),
            relations: Vec::new(),
            facts: Vec::new(),
            rules: Vec::new(),
            variables: BTreeMap::new(),
            constraints: Vec::new(),
            closed_world: Vec::new(),
        }
    }

    /// Renumbers fact ids in world order (`f0`, `f1`, ...).
    pub fn renumber_facts(&mut self) {
        for (i, fact) in self.facts.iter_mut().enumerate() {
            fact.id = format!("f{i}");
        }
    }

    /// Checks the pilot bounds and structural invariants.
    ///
    /// # Errors
    ///
    /// A description of the first violated invariant.
    pub fn validate(&self) -> Result<(), String> {
        if self.variables.len() > MAX_VARIABLES {
            return Err(format!(
                "{} variables exceeds the {MAX_VARIABLES}-variable bound",
                self.variables.len()
            ));
        }
        for (var, domain) in &self.variables {
            if domain.is_empty() || domain.len() > MAX_DOMAIN {
                return Err(format!(
                    "variable {var} has domain size {} (allowed 1..={MAX_DOMAIN})",
                    domain.len()
                ));
            }
        }
        for fact in &self.facts {
            if !self.entities.contains(&fact.atom.subject)
                || !self.entities.contains(&fact.atom.object)
            {
                return Err(format!("fact {} mentions an undeclared entity", fact.id));
            }
        }
        for rule in &self.rules {
            for premise in &rule.premises {
                if !self.entities.contains(&premise.subject)
                    || !self.entities.contains(&premise.object)
                {
                    return Err(format!("rule {} mentions an undeclared entity", rule.id));
                }
            }
        }
        Ok(())
    }

    /// Declares whether `predicate` composes transitively here.
    #[must_use]
    pub fn is_transitive(&self, predicate: &str) -> bool {
        self.relations
            .iter()
            .any(|r| r.predicate == predicate && r.transitive)
    }

    /// Whether `predicate` is explicitly closed-world.
    #[must_use]
    pub fn is_closed_world(&self, predicate: &str) -> bool {
        self.closed_world.iter().any(|p| p == predicate)
    }
}

impl Default for World {
    fn default() -> Self {
        Self::new()
    }
}

/// The question asked of a world.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Query {
    /// Which entities are reachable from `source` under `predicate`?
    Reachable {
        /// Relation to follow.
        predicate: String,
        /// Starting entity.
        source: String,
    },
    /// Does the ground atom hold?
    Atom {
        /// Subject.
        subject: String,
        /// Predicate.
        predicate: String,
        /// Object.
        object: String,
    },
    /// What value does a finite-domain variable take?
    ConstraintValue {
        /// Variable name.
        variable: String,
    },
}

/// One answer option.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Candidate {
    /// Stable option id (the answer id the oracle reports).
    pub id: String,
    /// Optional natural-language description.
    pub description: Option<String>,
}

/// A question over a world.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Question {
    /// Natural-language question text.
    pub text: String,
    /// The formal query.
    pub query: Query,
    /// The ballot.
    pub candidates: Vec<Candidate>,
}

impl Question {
    /// Candidate ids in ballot order.
    #[must_use]
    pub fn candidate_ids(&self) -> Vec<String> {
        self.candidates.iter().map(|c| c.id.clone()).collect()
    }
}

/// A world plus the question asked of it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Scenario {
    /// The latent world.
    pub world: World,
    /// The question.
    pub question: Question,
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn world_with(vars: BTreeMap<String, Vec<String>>) -> World {
        World {
            entities: vec!["a".into(), "b".into()],
            relations: vec![RelationDecl {
                predicate: "depends_on".into(),
                transitive: true,
            }],
            facts: vec![Fact {
                id: "f0".into(),
                atom: Atom::new("a", "depends_on", "b"),
                polarity: Polarity::Positive,
            }],
            rules: Vec::new(),
            variables: vars,
            constraints: Vec::new(),
            closed_world: Vec::new(),
        }
    }

    #[test]
    fn validates_pilot_bounds() {
        let mut vars = BTreeMap::new();
        for i in 0..9 {
            vars.insert(format!("v{i}"), vec!["x".to_string()]);
        }
        assert!(world_with(vars).validate().is_err());

        let mut vars = BTreeMap::new();
        vars.insert(
            "v0".to_string(),
            vec!["1".to_string(), "2".into(), "3".into(), "4".into(), "5".into()],
        );
        assert!(world_with(vars).validate().is_err());

        let mut vars = BTreeMap::new();
        vars.insert("v0".to_string(), vec!["1".to_string(), "2".into()]);
        assert!(world_with(vars).validate().is_ok());
    }

    #[test]
    fn transitivity_is_declared_not_assumed() {
        let mut w = world_with(BTreeMap::new());
        assert!(w.is_transitive("depends_on"));
        assert!(!w.is_transitive("supports"));
        w.relations.clear();
        assert!(!w.is_transitive("depends_on"));
    }

    #[test]
    fn closed_world_is_explicit() {
        let mut w = world_with(BTreeMap::new());
        assert!(!w.is_closed_world("depends_on"));
        w.closed_world.push("depends_on".into());
        assert!(w.is_closed_world("depends_on"));
    }
}
