//! Minimal internal proof certificates and an independent verifier.
//!
//! Proof structures are private to the engine: they are never serialized
//! into a response, a trace or a public type. A certificate is *untrusted*
//! until [`verify`] checks it against the normalized evidence and the
//! closed rule set below. The verifier deliberately re-checks every side
//! condition itself instead of calling the constructor helpers.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub(crate) use crate::facts::EvidenceAtom as Atom;
use crate::facts::{
    ConstraintEvidence, SpannedConstraint, SpannedDomain, SpannedRelation, SpannedRule,
};

/// Certificate format version. Bumped whenever the encoding changes.
pub(crate) const PROOF_VERSION: u32 = 1;
/// Maximum number of proof nodes accepted.
pub(crate) const MAX_PROOF_NODES: usize = 64;
/// Maximum rule depth accepted.
pub(crate) const MAX_PROOF_DEPTH: usize = 16;

/// The closed set of proof constructors.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum RuleId {
    /// One extracted Horn rule applied to proved premises.
    HornImplication,
    /// An explicit negative assertion of the concluded atom.
    ExplicitNegation,
    /// A finite-domain assignment proved unique by exhaustive enumeration.
    ConstraintUnique,
    /// One stated dependency edge proves reachability of its object.
    DependsEdge,
    /// Two reachability premises compose transitively.
    DependsTransitive,
}

impl RuleId {
    /// Stable wire code.
    pub(crate) fn code(self) -> &'static str {
        match self {
            Self::HornImplication => "horn_implication",
            Self::ExplicitNegation => "explicit_negation",
            Self::ConstraintUnique => "constraint_unique",
            Self::DependsEdge => "depends_edge",
            Self::DependsTransitive => "depends_transitive",
        }
    }
}

/// One evidence leaf: an extracted relation or an extracted rule.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum Leaf {
    /// A relation sentence. `positive` is false for explicit negation.
    Relation {
        /// Index into the extractor's relation sequence (text order).
        index: usize,
        /// The extracted atom.
        atom: Atom,
        /// Whether the sentence asserts or denies the atom.
        positive: bool,
        /// Byte span start.
        start: usize,
        /// Byte span end.
        end: usize,
    },
    /// A Horn rule sentence.
    Rule {
        /// Index into the extractor's rule sequence (text order).
        index: usize,
        /// The rule's positive premises, in stated order.
        premises: Vec<Atom>,
        /// The rule's conclusion.
        conclusion: Atom,
        /// Byte span start.
        start: usize,
        /// Byte span end.
        end: usize,
    },
    /// A finite-domain declaration sentence.
    Domain {
        /// Index into the extractor's domain sequence (text order).
        index: usize,
        /// Variable name.
        var: String,
        /// Declared values.
        values: Vec<String>,
        /// Byte span start.
        start: usize,
        /// Byte span end.
        end: usize,
    },
    /// A finite-domain constraint sentence.
    Constraint {
        /// Index into the extractor's constraint sequence (text order).
        index: usize,
        /// The parsed constraint.
        constraint: ConstraintEvidence,
        /// Byte span start.
        start: usize,
        /// Byte span end.
        end: usize,
    },
}

impl Leaf {
    fn sort_key(&self) -> (u8, usize) {
        match self {
            Self::Relation { index, .. } => (0, *index),
            Self::Rule { index, .. } => (1, *index),
            Self::Domain { index, .. } => (2, *index),
            Self::Constraint { index, .. } => (3, *index),
        }
    }
}

/// A reference to an earlier proof element.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(tag = "kind", content = "index", rename_all = "snake_case")]
pub(crate) enum Premise {
    /// A leaf in [`Certificate::leaves`].
    Leaf(usize),
    /// A node earlier in [`Certificate::nodes`].
    Node(usize),
}

/// One rule application.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct ProofNode {
    /// Which constructor.
    pub rule: RuleId,
    /// Premises; for [`RuleId::HornImplication`] the first is the rule leaf.
    pub premises: Vec<Premise>,
    /// What the node concludes.
    pub conclusion: Atom,
}

/// A proof certificate. Untrusted input to [`verify`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Certificate {
    /// Format version.
    pub version: u32,
    /// Evidence leaves in canonical order.
    pub leaves: Vec<Leaf>,
    /// Rule applications in topological order; the last one is the root.
    pub nodes: Vec<ProofNode>,
    /// The root conclusion.
    pub conclusion: Atom,
    /// The candidate the proof claims.
    pub candidate: String,
    /// Hex SHA-256 over the canonical encoding without this field.
    pub digest: String,
}

impl Certificate {
    /// Canonical bytes: deterministic serde JSON of the digest-bearing
    /// fields in declaration order. Leaves and premises must already be in
    /// canonical order (enforced by the verifier).
    fn canonical_bytes(&self) -> Vec<u8> {
        // Length-prefixed fields: unambiguous for any atom text and
        // infallible (no serialization error path to unwrap).
        fn put(out: &mut String, part: &str) {
            out.push_str(&part.len().to_string());
            out.push(':');
            out.push_str(part);
        }
        fn put_atom(out: &mut String, atom: &Atom) {
            put(out, &atom.subject);
            put(out, &atom.predicate);
            put(out, &atom.object);
        }
        let mut out = String::new();
        put(&mut out, &self.version.to_string());
        for leaf in &self.leaves {
            match leaf {
                Leaf::Relation { index, atom, positive, start, end } => {
                    put(&mut out, "relation");
                    put(&mut out, &index.to_string());
                    put_atom(&mut out, atom);
                    put(&mut out, if *positive { "positive" } else { "negative" });
                    put(&mut out, &start.to_string());
                    put(&mut out, &end.to_string());
                }
                Leaf::Rule { index, premises, conclusion, start, end } => {
                    put(&mut out, "rule");
                    put(&mut out, &index.to_string());
                    for premise in premises {
                        put_atom(&mut out, premise);
                    }
                    put(&mut out, "then");
                    put_atom(&mut out, conclusion);
                    put(&mut out, &start.to_string());
                    put(&mut out, &end.to_string());
                }
                Leaf::Domain { index, var, values, start, end } => {
                    put(&mut out, "domain");
                    put(&mut out, &index.to_string());
                    put(&mut out, var);
                    for value in values {
                        put(&mut out, value);
                    }
                    put(&mut out, &start.to_string());
                    put(&mut out, &end.to_string());
                }
                Leaf::Constraint { index, constraint, start, end } => {
                    put(&mut out, "constraint");
                    put(&mut out, &index.to_string());
                    put(&mut out, &format!("{constraint:?}"));
                    put(&mut out, &start.to_string());
                    put(&mut out, &end.to_string());
                }
            }
        }
        for node in &self.nodes {
            put(&mut out, node.rule.code());
            for premise in &node.premises {
                match premise {
                    Premise::Leaf(i) => {
                        put(&mut out, "leaf");
                        put(&mut out, &i.to_string());
                    }
                    Premise::Node(i) => {
                        put(&mut out, "node");
                        put(&mut out, &i.to_string());
                    }
                }
            }
            put_atom(&mut out, &node.conclusion);
        }
        put_atom(&mut out, &self.conclusion);
        put(&mut out, &self.candidate);
        out.into_bytes()
    }

    /// Recomputes the canonical digest.
    pub(crate) fn compute_digest(&self) -> String {
        use std::fmt::Write as _;

        let digest = Sha256::digest(self.canonical_bytes());
        let mut hex = String::with_capacity(64);
        for byte in digest {
            let _ = write!(hex, "{byte:02x}");
        }
        hex
    }

    /// Sorts leaves canonically, remaps premise references, sorts the
    /// non-rule premises of every node, and recomputes the digest.
    /// Equivalent certificates built in different orders converge here.
    pub(crate) fn canonicalize(mut self) -> Self {
        let mut order: Vec<usize> = (0..self.leaves.len()).collect();
        order.sort_by_key(|i| self.leaves[*i].sort_key());
        let mut remap = vec![0usize; order.len()];
        for (new, old) in order.iter().enumerate() {
            remap[*old] = new;
        }
        let sorted: Vec<Leaf> = order.iter().map(|i| self.leaves[*i].clone()).collect();
        self.leaves = sorted;
        let node_atoms: Vec<(String, String, String)> = self
            .nodes
            .iter()
            .map(|n| {
                (
                    n.conclusion.subject.clone(),
                    n.conclusion.predicate.clone(),
                    n.conclusion.object.clone(),
                )
            })
            .collect();
        for node in &mut self.nodes {
            for premise in &mut node.premises {
                if let Premise::Leaf(index) = premise {
                    *index = remap[*index];
                }
            }
            if node.rule == RuleId::HornImplication && node.premises.len() > 1 {
                let (_rule, rest) = node.premises.split_at_mut(1);
                rest.sort_by(|a, b| {
                    atom_sort_key(*a, &node_atoms).cmp(&atom_sort_key(*b, &node_atoms))
                });
            }
        }
        self.digest = self.compute_digest();
        self
    }
}

fn atom_sort_key(
    premise: Premise,
    node_atoms: &[(String, String, String)],
) -> (String, String, String) {
    match premise {
        Premise::Node(i) => node_atoms[i].clone(),
        Premise::Leaf(i) => (String::new(), String::new(), i.to_string()),
    }
}

/// Evidence the verifier checks certificates against.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ProofInput {
    /// Extracted relation sentences in text order.
    pub relations: Vec<SpannedRelation>,
    /// Extracted rule sentences in text order.
    pub rules: Vec<SpannedRule>,
    /// Extracted finite-domain declarations in text order.
    pub domains: Vec<SpannedDomain>,
    /// Extracted finite-domain constraints in text order.
    pub constraints: Vec<SpannedConstraint>,
    /// Predicates declared transitive in this input.
    pub transitive: Vec<String>,
    /// Candidate ids on the ballot.
    pub candidates: Vec<String>,
    /// The proposition asked.
    pub query: Atom,
}

/// What a verified proof establishes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Verified {
    /// The candidate id the proof supports (`"yes"` for an atom query).
    pub answer: String,
    /// The root conclusion.
    pub conclusion: Atom,
}

/// Why a certificate was rejected.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub(crate) enum ProofError {
    /// Unknown format version.
    #[error("unsupported proof version {0}")]
    Version(u32),
    /// No nodes.
    #[error("empty proof")]
    Empty,
    /// More nodes than the bound.
    #[error("proof has more than {MAX_PROOF_NODES} nodes")]
    TooLarge,
    /// Deeper than the bound.
    #[error("proof is deeper than {MAX_PROOF_DEPTH}")]
    TooDeep,
    /// Leaves not strictly sorted and unique.
    #[error("leaves are not in canonical order")]
    LeafOrder,
    /// A leaf does not match the extracted evidence.
    #[error("leaf {0} does not match the evidence")]
    LeafMismatch(usize),
    /// Premise index out of range.
    #[error("premise reference out of range")]
    PremiseRef,
    /// A premise refers to a node not strictly earlier.
    #[error("premise is not earlier in the proof")]
    Cycle,
    /// Wrong number of premises for the constructor.
    #[error("wrong premise count for {0}")]
    Arity(&'static str),
    /// Premises do not match the rule shape.
    #[error("premises do not match the rule shape")]
    Shape,
    /// A negative relation was used as a positive premise.
    #[error("negative evidence used as a premise")]
    NegativePremise,
    /// Root conclusion differs from the certificate conclusion.
    #[error("root conclusion mismatch")]
    Root,
    /// Conclusion does not answer the query.
    #[error("conclusion does not answer the query")]
    Query,
    /// Claimed candidate is not on the ballot or is not the proved answer.
    #[error("candidate is not the proved answer on the ballot")]
    Candidate,
    /// Digest does not match the contents.
    #[error("digest mismatch")]
    Digest,
}

/// Verifies a certificate against evidence and the query.
///
/// # Errors
///
/// The first violated invariant, as a [`ProofError`].
pub(crate) fn verify(cert: &Certificate, input: &ProofInput) -> Result<Verified, ProofError> {
    check_envelope(cert)?;
    check_leaves(cert, input)?;
    check_nodes(cert, input)?;
    check_result(cert, input)
}

fn check_envelope(cert: &Certificate) -> Result<(), ProofError> {
    if cert.version != PROOF_VERSION {
        return Err(ProofError::Version(cert.version));
    }
    if cert.nodes.is_empty() {
        return Err(ProofError::Empty);
    }
    if cert.nodes.len() > MAX_PROOF_NODES {
        return Err(ProofError::TooLarge);
    }
    Ok(())
}

fn check_leaves(cert: &Certificate, input: &ProofInput) -> Result<(), ProofError> {
    let mut previous: Option<(u8, usize)> = None;
    for (i, leaf) in cert.leaves.iter().enumerate() {
        let key = leaf.sort_key();
        if previous.is_some_and(|p| p >= key) {
            return Err(ProofError::LeafOrder);
        }
        previous = Some(key);
        match leaf {
            Leaf::Relation { index, atom, positive, start, end } => {
                let Some(ev) = input.relations.get(*index) else {
                    return Err(ProofError::LeafMismatch(i));
                };
                if &ev.atom != atom
                    || ev.positive != *positive
                    || ev.start != *start
                    || ev.end != *end
                {
                    return Err(ProofError::LeafMismatch(i));
                }
            }
            Leaf::Rule { index, premises, conclusion, start, end } => {
                let Some(ev) = input.rules.get(*index) else {
                    return Err(ProofError::LeafMismatch(i));
                };
                if &ev.premises != premises
                    || &ev.conclusion != conclusion
                    || ev.start != *start
                    || ev.end != *end
                {
                    return Err(ProofError::LeafMismatch(i));
                }
            }
            Leaf::Domain { index, var, values, start, end } => {
                let Some(ev) = input.domains.get(*index) else {
                    return Err(ProofError::LeafMismatch(i));
                };
                if &ev.var != var || &ev.values != values || ev.start != *start || ev.end != *end {
                    return Err(ProofError::LeafMismatch(i));
                }
            }
            Leaf::Constraint { index, constraint, start, end } => {
                let Some(ev) = input.constraints.get(*index) else {
                    return Err(ProofError::LeafMismatch(i));
                };
                if &ev.constraint != constraint || ev.start != *start || ev.end != *end {
                    return Err(ProofError::LeafMismatch(i));
                }
            }
        }
    }
    Ok(())
}

fn check_nodes(cert: &Certificate, input: &ProofInput) -> Result<(), ProofError> {
    let mut depths: Vec<usize> = Vec::with_capacity(cert.nodes.len());
    for (i, node) in cert.nodes.iter().enumerate() {
        let mut depth = 1usize;
        for premise in &node.premises {
            match premise {
                Premise::Leaf(index) => {
                    if *index >= cert.leaves.len() {
                        return Err(ProofError::PremiseRef);
                    }
                }
                Premise::Node(index) => {
                    if *index >= i {
                        return Err(ProofError::Cycle);
                    }
                    depth = depth.max(depths[*index] + 1);
                }
            }
        }
        if depth > MAX_PROOF_DEPTH {
            return Err(ProofError::TooDeep);
        }
        depths.push(depth);
        check_rule(cert, node, input)?;
    }
    Ok(())
}

/// Independently enumerates the finite-domain evidence and returns the value
/// of `var` only when every solution agrees on it, at least one solution
/// exists, and the search is within the pilot bounds (8 variables, domain 4,
/// 65,536 assignments).
fn decided_value(input: &ProofInput, var: &str) -> Option<String> {
    use std::collections::BTreeMap;

    fn walk(
        vars: &[(&String, &Vec<String>)],
        at: usize,
        input: &ProofInput,
        current: &mut BTreeMap<String, String>,
        out: &mut Vec<BTreeMap<String, String>>,
    ) {
        if at == vars.len() {
            let value = |name: &str| current.get(name).map(String::as_str);
            let ok = input.constraints.iter().all(|c| match &c.constraint {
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
            if ok {
                out.push(current.clone());
            }
            return;
        }
        let (name, domain) = vars[at];
        for value in domain {
            current.insert((*name).clone(), value.clone());
            walk(vars, at + 1, input, current, out);
        }
        current.remove(name);
    }

    let mut domains: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for domain in &input.domains {
        match domains.get(&domain.var) {
            Some(existing) if existing != &domain.values => return None,
            Some(_) => {}
            None => {
                domains.insert(domain.var.clone(), domain.values.clone());
            }
        }
    }
    if domains.len() > 8 || domains.values().any(|d| d.is_empty() || d.len() > 4) {
        return None;
    }
    let space: usize = domains.values().map(Vec::len).product();
    if space > 65_536 {
        return None;
    }
    let vars: Vec<(&String, &Vec<String>)> = domains.iter().collect();
    let mut solutions: Vec<BTreeMap<String, String>> = Vec::new();
    let mut current = BTreeMap::new();
    walk(&vars, 0, input, &mut current, &mut solutions);
    let first = solutions.first()?.get(var)?.clone();
    solutions.iter().all(|assignment| assignment.get(var) == Some(&first)).then_some(first)
}

fn check_rule(cert: &Certificate, node: &ProofNode, input: &ProofInput) -> Result<(), ProofError> {
    match node.rule {
        RuleId::HornImplication => {
            let Some(Premise::Leaf(rule_index)) = node.premises.first() else {
                return Err(ProofError::Shape);
            };
            let Leaf::Rule { premises: rule_premises, conclusion, .. } =
                cert.leaves.get(*rule_index).ok_or(ProofError::PremiseRef)?
            else {
                return Err(ProofError::Shape);
            };
            if node.premises.len() != rule_premises.len() + 1 {
                return Err(ProofError::Arity(node.rule.code()));
            }
            if &node.conclusion != conclusion {
                return Err(ProofError::Shape);
            }
            let mut proved = Vec::new();
            for premise in &node.premises[1..] {
                proved.push(premise_atom(*premise, cert)?);
            }
            // Multiset equality against the rule's premises.
            let mut wanted = rule_premises.clone();
            wanted.sort();
            proved.sort();
            if wanted != proved {
                return Err(ProofError::Shape);
            }
        }
        RuleId::ExplicitNegation => {
            if node.premises.len() != 1 {
                return Err(ProofError::Arity(node.rule.code()));
            }
            let Premise::Leaf(index) = node.premises[0] else {
                return Err(ProofError::Shape);
            };
            match cert.leaves.get(index).ok_or(ProofError::PremiseRef)? {
                Leaf::Relation { atom, positive: false, .. } if atom == &node.conclusion => {}
                _ => return Err(ProofError::Shape),
            }
        }
        RuleId::ConstraintUnique => check_constraint_unique(cert, node, input)?,
        RuleId::DependsEdge => {
            if node.premises.len() != 1 {
                return Err(ProofError::Arity(node.rule.code()));
            }
            if !input.transitive.iter().any(|p| p == "depends_on") {
                return Err(ProofError::Shape);
            }
            let atom = premise_atom(node.premises[0], cert)?;
            if atom.predicate != "depends_on" || atom != node.conclusion {
                return Err(ProofError::Shape);
            }
        }
        RuleId::DependsTransitive => {
            if node.premises.len() != 2 {
                return Err(ProofError::Arity(node.rule.code()));
            }
            if !input.transitive.iter().any(|p| p == "depends_on") {
                return Err(ProofError::Shape);
            }
            let left = premise_atom(node.premises[0], cert)?;
            let right = premise_atom(node.premises[1], cert)?;
            if left.predicate != "depends_on"
                || right.predicate != "depends_on"
                || left.object != right.subject
                || node.conclusion != Atom::new(left.subject, "depends_on", right.object)
            {
                return Err(ProofError::Shape);
            }
        }
    }
    Ok(())
}

fn check_constraint_unique(
    cert: &Certificate,
    node: &ProofNode,
    input: &ProofInput,
) -> Result<(), ProofError> {
    if node.premises.len() < 2 {
        return Err(ProofError::Arity(node.rule.code()));
    }
    let Premise::Leaf(domain_index) = node.premises[0] else {
        return Err(ProofError::Shape);
    };
    let Leaf::Domain { var, .. } = cert.leaves.get(domain_index).ok_or(ProofError::PremiseRef)?
    else {
        return Err(ProofError::Shape);
    };
    if var != &node.conclusion.subject || node.conclusion.predicate != "value" {
        return Err(ProofError::Shape);
    }
    let mut cited = Vec::new();
    for premise in &node.premises[1..] {
        let Premise::Leaf(index) = premise else {
            return Err(ProofError::Shape);
        };
        match cert.leaves.get(*index).ok_or(ProofError::PremiseRef)? {
            Leaf::Constraint { index, .. } => cited.push(*index),
            _ => return Err(ProofError::Shape),
        }
    }
    cited.sort_unstable();
    let all: Vec<usize> = (0..input.constraints.len()).collect();
    if cited != all {
        return Err(ProofError::Shape);
    }
    let decided = decided_value(input, var).ok_or(ProofError::Shape)?;
    if decided != node.conclusion.object {
        return Err(ProofError::Shape);
    }
    Ok(())
}

fn check_result(cert: &Certificate, input: &ProofInput) -> Result<Verified, ProofError> {
    let Some(root) = cert.nodes.last() else {
        return Err(ProofError::Empty);
    };
    if root.conclusion != cert.conclusion {
        return Err(ProofError::Root);
    }
    let expected = match root.rule {
        RuleId::HornImplication => {
            if cert.conclusion != input.query {
                return Err(ProofError::Query);
            }
            "yes".to_string()
        }
        RuleId::ExplicitNegation => {
            if cert.conclusion != input.query {
                return Err(ProofError::Query);
            }
            "no".to_string()
        }
        RuleId::ConstraintUnique => {
            if input.query.subject != cert.conclusion.subject
                || input.query.predicate != "value"
                || cert.conclusion.predicate != "value"
            {
                return Err(ProofError::Query);
            }
            cert.conclusion.object.clone()
        }
        RuleId::DependsEdge | RuleId::DependsTransitive => {
            if input.query.subject != cert.conclusion.subject
                || input.query.predicate != "reachable"
                || cert.conclusion.predicate != "depends_on"
            {
                return Err(ProofError::Query);
            }
            cert.conclusion.object.clone()
        }
    };
    if cert.candidate != expected || !input.candidates.contains(&expected) {
        return Err(ProofError::Candidate);
    }
    if cert.digest != cert.compute_digest() {
        return Err(ProofError::Digest);
    }
    Ok(Verified { answer: cert.candidate.clone(), conclusion: cert.conclusion.clone() })
}

/// Resolves a premise to its atom, rejecting negative relation leaves.
fn atom_of(premise: Premise, cert: &Certificate) -> Result<Atom, ProofError> {
    match premise {
        Premise::Leaf(i) => match cert.leaves.get(i).ok_or(ProofError::PremiseRef)? {
            Leaf::Relation { atom, positive, .. } => {
                if *positive {
                    Ok(atom.clone())
                } else {
                    Err(ProofError::NegativePremise)
                }
            }
            Leaf::Rule { .. } | Leaf::Domain { .. } | Leaf::Constraint { .. } => {
                Err(ProofError::Shape)
            }
        },
        Premise::Node(i) => {
            cert.nodes.get(i).map(|n| n.conclusion.clone()).ok_or(ProofError::PremiseRef)
        }
    }
}

fn premise_atom(premise: Premise, cert: &Certificate) -> Result<Atom, ProofError> {
    atom_of(premise, cert)
}

/// Builder used by the proposing code. The verifier never calls it.
#[derive(Debug, Default)]
pub(crate) struct ProofBuilder {
    leaves: Vec<Leaf>,
    nodes: Vec<ProofNode>,
}

impl ProofBuilder {
    /// Adds a relation leaf, returning its leaf index.
    pub(crate) fn relation(&mut self, index: usize, ev: &SpannedRelation) -> usize {
        self.leaves.push(Leaf::Relation {
            index,
            atom: ev.atom.clone(),
            positive: ev.positive,
            start: ev.start,
            end: ev.end,
        });
        self.leaves.len() - 1
    }

    /// Adds a rule leaf, returning its leaf index.
    pub(crate) fn rule(&mut self, index: usize, ev: &SpannedRule) -> usize {
        self.leaves.push(Leaf::Rule {
            index,
            premises: ev.premises.clone(),
            conclusion: ev.conclusion.clone(),
            start: ev.start,
            end: ev.end,
        });
        self.leaves.len() - 1
    }

    /// Applies one Horn rule to the rule leaf and proved premises.
    pub(crate) fn horn(
        &mut self,
        rule_leaf: usize,
        premise_refs: Vec<Premise>,
        conclusion: Atom,
    ) -> usize {
        let mut premises = vec![Premise::Leaf(rule_leaf)];
        premises.extend(premise_refs);
        self.nodes.push(ProofNode { rule: RuleId::HornImplication, premises, conclusion });
        self.nodes.len() - 1
    }

    /// Adds a finite-domain declaration leaf.
    pub(crate) fn domain(&mut self, index: usize, ev: &SpannedDomain) -> usize {
        self.leaves.push(Leaf::Domain {
            index,
            var: ev.var.clone(),
            values: ev.values.clone(),
            start: ev.start,
            end: ev.end,
        });
        self.leaves.len() - 1
    }

    /// Adds a finite-domain constraint leaf.
    pub(crate) fn constraint(&mut self, index: usize, ev: &SpannedConstraint) -> usize {
        self.leaves.push(Leaf::Constraint {
            index,
            constraint: ev.constraint.clone(),
            start: ev.start,
            end: ev.end,
        });
        self.leaves.len() - 1
    }

    /// Proves a variable's unique value from a domain leaf and every
    /// constraint leaf.
    pub(crate) fn constraint_unique(
        &mut self,
        domain_leaf: usize,
        mut constraint_leaves: Vec<usize>,
        conclusion: Atom,
    ) -> usize {
        constraint_leaves.sort_unstable();
        let mut premises = vec![Premise::Leaf(domain_leaf)];
        premises.extend(constraint_leaves.into_iter().map(Premise::Leaf));
        self.nodes.push(ProofNode { rule: RuleId::ConstraintUnique, premises, conclusion });
        self.nodes.len() - 1
    }

    /// Proves one dependency edge.
    pub(crate) fn edge(&mut self, relation_leaf: usize, conclusion: Atom) -> usize {
        self.nodes.push(ProofNode {
            rule: RuleId::DependsEdge,
            premises: vec![Premise::Leaf(relation_leaf)],
            conclusion,
        });
        self.nodes.len() - 1
    }

    /// Composes two reachability proofs (a node and a further premise).
    pub(crate) fn transitive(&mut self, left: usize, right: Premise, conclusion: Atom) -> usize {
        self.nodes.push(ProofNode {
            rule: RuleId::DependsTransitive,
            premises: vec![Premise::Node(left), right],
            conclusion,
        });
        self.nodes.len() - 1
    }

    /// Asserts the negation of `conclusion` from one negative relation leaf.
    pub(crate) fn negation(&mut self, relation_leaf: usize, conclusion: Atom) -> usize {
        self.nodes.push(ProofNode {
            rule: RuleId::ExplicitNegation,
            premises: vec![Premise::Leaf(relation_leaf)],
            conclusion,
        });
        self.nodes.len() - 1
    }

    /// Finalizes into a canonical certificate for `candidate`, or `None`
    /// when no rule was applied.
    pub(crate) fn finish(self, candidate: String) -> Option<Certificate> {
        let conclusion = self.nodes.last()?.conclusion.clone();
        let mut cert = Certificate {
            version: PROOF_VERSION,
            leaves: self.leaves,
            nodes: self.nodes,
            conclusion,
            candidate,
            digest: String::new(),
        };
        cert.digest = cert.compute_digest();
        Some(cert.canonicalize())
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

    use super::*;

    fn atom(s: &str, p: &str, o: &str) -> Atom {
        Atom::new(s, p, o)
    }

    fn relation(index: u32, s: &str, p: &str, o: &str, positive: bool) -> SpannedRelation {
        SpannedRelation {
            atom: atom(s, p, o),
            positive,
            start: index as usize * 10,
            end: index as usize * 10 + 5,
        }
    }

    fn rule() -> SpannedRule {
        SpannedRule {
            premises: vec![atom("a", "supports", "b"), atom("b", "supports", "c")],
            conclusion: atom("a", "implies", "c"),
            start: 100,
            end: 160,
        }
    }

    fn input() -> ProofInput {
        ProofInput {
            relations: vec![
                relation(0, "a", "supports", "b", true),
                relation(1, "b", "supports", "c", true),
            ],
            rules: vec![rule()],
            domains: Vec::new(),
            constraints: Vec::new(),
            transitive: Vec::new(),
            candidates: vec!["yes".into(), "no".into()],
            query: atom("a", "implies", "c"),
        }
    }

    fn valid_cert() -> Certificate {
        let mut b = ProofBuilder::default();
        let r0 = b.relation(0, &input().relations[0]);
        let r1 = b.relation(1, &input().relations[1]);
        let rr = b.rule(0, &rule());
        b.horn(rr, vec![Premise::Leaf(r0), Premise::Leaf(r1)], atom("a", "implies", "c"));
        b.finish("yes".into()).expect("certificate")
    }

    #[test]
    fn valid_proof_verifies() {
        let v = verify(&valid_cert(), &input()).expect("valid");
        assert_eq!(v.answer, "yes");
        assert_eq!(v.conclusion, atom("a", "implies", "c"));
    }

    #[test]
    fn forged_conclusion_is_rejected() {
        let mut cert = valid_cert();
        cert.nodes[0].conclusion = atom("a", "implies", "b");
        cert.conclusion = atom("a", "implies", "b");
        cert.digest = cert.compute_digest();
        assert_eq!(verify(&cert, &input()), Err(ProofError::Shape));
    }

    #[test]
    fn bad_premise_index_is_rejected() {
        let mut cert = valid_cert();
        cert.nodes[0].premises[1] = Premise::Node(7);
        cert.digest = cert.compute_digest();
        assert_eq!(verify(&cert, &input()), Err(ProofError::Cycle));
    }

    #[test]
    fn unsupported_version_is_rejected() {
        let mut cert = valid_cert();
        cert.version = 99;
        cert.digest = cert.compute_digest();
        assert_eq!(verify(&cert, &input()), Err(ProofError::Version(99)));
    }

    #[test]
    fn wrong_candidate_is_rejected() {
        let mut cert = valid_cert();
        cert.candidate = "no".into();
        cert.digest = cert.compute_digest();
        assert_eq!(verify(&cert, &input()), Err(ProofError::Candidate));
    }

    #[test]
    fn stale_digest_is_rejected() {
        let mut cert = valid_cert();
        cert.nodes[0].premises.pop();
        assert_eq!(verify(&cert, &input()), Err(ProofError::Arity("horn_implication")));
    }

    #[test]
    fn mutated_leaf_is_rejected() {
        let mut cert = valid_cert();
        cert.leaves[0] = Leaf::Relation {
            index: 0,
            atom: atom("a", "supports", "c"),
            positive: true,
            start: 0,
            end: 5,
        };
        cert = cert.canonicalize();
        assert_eq!(verify(&cert, &input()), Err(ProofError::LeafMismatch(0)));
    }

    #[test]
    fn negative_premise_is_rejected() {
        let mut inp = input();
        inp.relations[0] = relation(0, "a", "supports", "b", false);
        let mut b = ProofBuilder::default();
        let r0 = b.relation(0, &inp.relations[0]);
        let r1 = b.relation(1, &inp.relations[1]);
        let rr = b.rule(0, &rule());
        b.horn(rr, vec![Premise::Leaf(r0), Premise::Leaf(r1)], atom("a", "implies", "c"));
        let cert = b.finish("yes".into()).expect("certificate");
        assert_eq!(verify(&cert, &inp), Err(ProofError::NegativePremise));
    }

    #[test]
    fn rule_premise_mismatch_is_rejected() {
        let mut inp = input();
        inp.rules[0].premises = vec![atom("a", "supports", "b")];
        let mut b = ProofBuilder::default();
        let r0 = b.relation(0, &inp.relations[0]);
        let r1 = b.relation(1, &inp.relations[1]);
        let rr = b.rule(0, &inp.rules[0]);
        b.horn(rr, vec![Premise::Leaf(r0), Premise::Leaf(r1)], atom("a", "implies", "c"));
        let cert = b.finish("yes".into()).expect("certificate");
        assert_eq!(verify(&cert, &inp), Err(ProofError::Arity("horn_implication")));
    }

    #[test]
    fn equivalent_constructions_share_a_digest() {
        let mut a = ProofBuilder::default();
        let r0 = a.relation(0, &input().relations[0]);
        let r1 = a.relation(1, &input().relations[1]);
        let rr = a.rule(0, &rule());
        a.horn(rr, vec![Premise::Leaf(r0), Premise::Leaf(r1)], atom("a", "implies", "c"));
        let a = a.finish("yes".into()).expect("certificate");

        let mut b = ProofBuilder::default();
        let r1 = b.relation(1, &input().relations[1]);
        let rr = b.rule(0, &rule());
        let r0 = b.relation(0, &input().relations[0]);
        b.horn(rr, vec![Premise::Leaf(r1), Premise::Leaf(r0)], atom("a", "implies", "c"));
        let b = b.finish("yes".into()).expect("certificate");

        assert_eq!(a.digest, b.digest);
        assert_eq!(a, b);
    }

    #[test]
    fn negation_proof_verifies_and_requires_negative_evidence() {
        let mut inp = input();
        inp.relations.push(relation(2, "a", "implies", "c", false));
        inp.query = atom("a", "implies", "c");
        let mut b = ProofBuilder::default();
        let leaf = b.relation(2, &inp.relations[2]);
        b.negation(leaf, atom("a", "implies", "c"));
        let cert = b.finish("no".into()).expect("certificate");
        let v = verify(&cert, &inp).expect("valid negative proof");
        assert_eq!(v.answer, "no");

        // A positive leaf cannot prove a negation.
        let mut b = ProofBuilder::default();
        let leaf = b.relation(0, &inp.relations[0]);
        b.negation(leaf, atom("a", "implies", "c"));
        let cert = b.finish("no".into()).expect("certificate");
        assert_eq!(verify(&cert, &inp), Err(ProofError::Shape));
    }

    fn finite_input() -> ProofInput {
        use crate::facts::{ConstraintEvidence, SpannedConstraint, SpannedDomain};

        ProofInput {
            relations: Vec::new(),
            rules: Vec::new(),
            domains: vec![SpannedDomain {
                var: "v0".into(),
                values: vec!["red".into(), "blue".into()],
                start: 0,
                end: 20,
            }],
            constraints: vec![
                SpannedConstraint {
                    constraint: ConstraintEvidence::Allowed {
                        var: "v0".into(),
                        values: vec!["red".into(), "blue".into()],
                    },
                    start: 22,
                    end: 45,
                },
                SpannedConstraint {
                    constraint: ConstraintEvidence::Forbidden {
                        var: "v0".into(),
                        values: vec!["blue".into()],
                    },
                    start: 47,
                    end: 65,
                },
            ],
            transitive: Vec::new(),
            candidates: vec!["red".into(), "blue".into()],
            query: atom("v0", "value", ""),
        }
    }

    fn constraint_cert(value: &str, cite_all: bool) -> Certificate {
        let input = finite_input();
        let mut b = ProofBuilder::default();
        let d = b.domain(0, &input.domains[0]);
        let c0 = b.constraint(0, &input.constraints[0]);
        let mut cited = vec![c0];
        if cite_all {
            cited.push(b.constraint(1, &input.constraints[1]));
        }
        b.constraint_unique(d, cited, atom("v0", "value", value));
        b.finish(value.into()).expect("certificate")
    }

    #[test]
    fn constraint_unique_proof_verifies() {
        let input = finite_input();
        let verified = verify(&constraint_cert("red", true), &input).expect("valid");
        assert_eq!(verified.answer, "red");
    }

    #[test]
    fn constraint_mutations_are_rejected() {
        let input = finite_input();
        // Wrong claimed value: the unique assignment is red.
        assert_eq!(verify(&constraint_cert("blue", true), &input), Err(ProofError::Shape));
        // Not every constraint cited.
        assert_eq!(verify(&constraint_cert("red", false), &input), Err(ProofError::Shape));
        // Removing evidence invalidates the cited leaf.
        let mut ambiguous = input.clone();
        ambiguous.constraints.pop();
        assert!(matches!(
            verify(&constraint_cert("red", true), &ambiguous),
            Err(ProofError::LeafMismatch(_))
        ));
        // A value outside the ballot is rejected.
        let mut narrow = input;
        narrow.candidates = vec!["blue".into()];
        assert_eq!(verify(&constraint_cert("red", true), &narrow), Err(ProofError::Candidate));
    }

    #[test]
    fn dependency_composition_verifies_and_rejects_a_broken_join() {
        let relations = vec![
            relation(0, "a", "depends_on", "b", true),
            relation(1, "b", "depends_on", "c", true),
        ];
        let input = ProofInput {
            relations: relations.clone(),
            rules: Vec::new(),
            domains: Vec::new(),
            constraints: Vec::new(),
            transitive: vec!["depends_on".into()],
            candidates: vec!["c".into()],
            query: atom("a", "reachable", ""),
        };
        let build = |conclusion: Atom| {
            let mut b = ProofBuilder::default();
            let e0 = b.relation(0, &relations[0]);
            let e1 = b.relation(1, &relations[1]);
            let edge = b.edge(e0, atom("a", "depends_on", "b"));
            b.transitive(edge, Premise::Leaf(e1), conclusion);
            b.finish("c".into()).expect("certificate")
        };
        assert!(verify(&build(atom("a", "depends_on", "c")), &input).is_ok());
        assert_eq!(verify(&build(atom("a", "depends_on", "b")), &input), Err(ProofError::Shape));
    }

    #[test]
    fn verifier_rejects_structural_mutations() {
        // Duplicate leaf breaks canonical ordering.
        let mut cert = valid_cert();
        let duplicate = cert.leaves[0].clone();
        cert.leaves.push(duplicate);
        cert = cert.canonicalize();
        assert_eq!(verify(&cert, &input()), Err(ProofError::LeafOrder));

        // Premise index out of range.
        let mut cert = valid_cert();
        cert.nodes[0].premises.push(Premise::Leaf(99));
        cert.digest = cert.compute_digest();
        assert_eq!(verify(&cert, &input()), Err(ProofError::PremiseRef));

        // Root conclusion disagrees with the certificate.
        let mut cert = valid_cert();
        cert.conclusion = atom("x", "y", "z");
        cert.digest = cert.compute_digest();
        assert_eq!(verify(&cert, &input()), Err(ProofError::Root));

        // Certificate conclusion does not answer the query.
        let cert = valid_cert();
        let mut inp = input();
        inp.query = atom("x", "y", "z");
        assert_eq!(verify(&cert, &inp), Err(ProofError::Query));

        // Tampered digest.
        let mut cert = valid_cert();
        cert.digest = "00".repeat(32);
        assert_eq!(verify(&cert, &input()), Err(ProofError::Digest));

        // First Horn premise is not a rule leaf.
        let mut cert = valid_cert();
        cert.nodes[0].premises[0] = Premise::Leaf(0);
        cert.digest = cert.compute_digest();
        assert_eq!(verify(&cert, &input()), Err(ProofError::Shape));

        // Node bound.
        let mut cert = valid_cert();
        let node = cert.nodes[0].clone();
        cert.nodes = vec![node; MAX_PROOF_NODES + 1];
        cert.digest = cert.compute_digest();
        assert_eq!(verify(&cert, &input()), Err(ProofError::TooLarge));
    }

    #[test]
    fn dependency_edge_requires_transitive_input_and_matching_conclusion() {
        let relations = vec![relation(0, "a", "depends_on", "b", true)];
        let mut input = ProofInput {
            relations: relations.clone(),
            rules: Vec::new(),
            domains: Vec::new(),
            constraints: Vec::new(),
            transitive: vec!["depends_on".into()],
            candidates: vec!["b".into()],
            query: atom("a", "reachable", ""),
        };
        let build = |conclusion: Atom| {
            let mut b = ProofBuilder::default();
            let edge = b.relation(0, &relations[0]);
            b.edge(edge, conclusion);
            b.finish("b".into()).expect("certificate")
        };
        assert!(verify(&build(atom("a", "depends_on", "b")), &input).is_ok());
        assert_eq!(
            verify(&build(atom("a", "depends_on", "c")), &input),
            Err(ProofError::Shape)
        );
        input.transitive.clear();
        assert_eq!(
            verify(&build(atom("a", "depends_on", "b")), &input),
            Err(ProofError::Shape)
        );
    }

    #[test]
    fn domain_leaf_must_match_the_evidence() {
        let input = finite_input();
        let mut b = ProofBuilder::default();
        let forged = crate::facts::SpannedDomain {
            var: "v1".into(),
            values: input.domains[0].values.clone(),
            start: input.domains[0].start,
            end: input.domains[0].end,
        };
        let domain = b.domain(0, &forged);
        let c0 = b.constraint(0, &input.constraints[0]);
        let c1 = b.constraint(1, &input.constraints[1]);
        b.constraint_unique(domain, vec![c0, c1], atom("v1", "value", "red"));
        let cert = b.finish("red".into()).expect("certificate");
        assert_eq!(verify(&cert, &input), Err(ProofError::LeafMismatch(0)));
    }
}
