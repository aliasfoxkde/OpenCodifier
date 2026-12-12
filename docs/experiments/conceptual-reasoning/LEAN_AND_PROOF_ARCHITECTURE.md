# Lean-Inspired Proof Architecture

## 1. What Lean contributes

Lean is an interactive theorem prover and dependently typed programming language. Its most important engineering lesson for this experiment is not syntax; it is the trust boundary.

Lean separates:
- A language and elaboration process for expressing theorems and constructing proof terms.
- Automation and tactics that search for or build proofs.
- A comparatively small trusted kernel that checks whether the resulting proof term has the claimed type.

Tactics are instructions for constructing proofs. The theorem is accepted because the kernel checks the resulting term, not because the tactic script looks persuasive. See the Lean Language Reference and Theorem Proving in Lean 4:
- https://lean-lang.org/doc/reference/latest/
- https://lean-lang.org/theorem_proving_in_lean4/Tactics
- https://lean-lang.org/faq/

This maps well to OpenCodifier:
- A planner proposes a route through concepts and inference operators.
- The engine constructs a proof certificate.
- A small deterministic verifier checks every premise, rule, side condition, and conclusion.
- The decision pipeline accepts, delegates, verifies, or abstains based on the verified result and policy.

The planner may be heuristic. The checker must not be.

## 2. Concepts worth borrowing

### 2.1 Propositions as types

A proposition can be represented by a type, and a proof is a value inhabiting that type. This is the Curry–Howard correspondence.

OpenCodifier need not adopt dependent types throughout the Rust codebase. It can use the same discipline in a restricted domain: a proof node can only be constructed by a rule whose input and output types match the claimed relation.

For example, a transitivity rule should accept two edges of the same declared transitive relation and produce an edge of that same relation. It must not accept arbitrary relation labels.

### 2.2 Explicit inference constructors

Represent permitted inference steps as a closed, versioned rule registry. Each rule declares:
- Its conclusion type.
- Required premise types.
- Arity and ordering constraints.
- Side conditions.
- Whether it is monotonic, symmetric, transitive, or otherwise composable.
- Its identifier and semantic version.

Unknown rules are rejected. Do not allow proof artifacts to contain arbitrary executable expressions.

### 2.3 Tactics versus kernel

A tactic may suggest which lemma or operator to apply. It is not part of the trusted proof boundary.

In OpenCodifier, the question-focused planner can:
- Select a candidate concept.
- Retrieve potentially relevant evidence.
- Propose an operator sequence.
- Prioritize a search frontier.

The proof verifier independently checks the result. A planner bug may cause missed proofs or wasted work, but it must not cause an invalid proof to be accepted.

This also defines the safe boundary for any future neural planner: it emits structured proposals, never a trusted conclusion.

### 2.4 Proof terms and proof certificates

Use a canonical proof DAG rather than storing an opaque explanation string.

A certificate should include:
- The claimed conclusion.
- Evidence leaf IDs and provenance references.
- Rule IDs and rule-registry version.
- Premise node IDs.
- Side-condition values.
- A deterministic topological ordering.
- A digest of the normalized evidence set and question scope.

The verifier checks that every leaf exists, every rule application is valid, and the root concludes exactly the requested proposition.

A human-readable explanation can be rendered from the verified DAG. Do not treat generated prose as proof.

### 2.5 Rewriting and normalization

Lean's rewriting/simplification concepts motivate canonicalizing equivalent structures before search. OpenCodifier should normalize entity references, relation identifiers, sets, and commutative premise collections where semantics permit.

Normalization must not erase meaning:
- Do not sort order-sensitive sequences.
- Do not normalize distinct source claims into one without preserving provenance.
- Do not treat duplicate evidence as extra votes unless the task defines that meaning.
- Do not apply algebraic identities to relation types that have not declared them.

### 2.6 Partial proof states and bounded search

A proof search can be viewed as a sequence of obligations still to discharge. Keep the search state explicit:
- Goal proposition.
- Known evidence.
- Unsatisfied premises.
- Candidate rules.
- Contradictions and assumptions.
- Remaining depth/node budget.

The engine may abandon an unsolved goal. A missing proof is not a proof of falsity.

## 3. Suggested internal Rust model

This is a conceptual shape, not an instruction to create all types in the first implementation:

~~~rust
struct EvidenceId(u32);
struct ProofNodeId(u32);
struct RuleId(&'static str);

enum Polarity {
    Positive,
    Negative,
}

enum ProofNode {
    Evidence {
        evidence_id: EvidenceId,
    },
    ApplyRule {
        rule_id: RuleId,
        premises: Vec<ProofNodeId>,
    },
}

struct ProofCertificate {
    conclusion: Proposition,
    nodes: Vec<ProofNode>,
    root: ProofNodeId,
    evidence_digest: [u8; 32],
    rule_registry_version: u32,
}
~~~

Keep the actual representation aligned with existing OpenCodifier types. Do not create a second candidate/question/evidence schema without a documented gap.

## 4. Separate evidence truth from inference truth

There are two independent correctness questions:

1. Did the extractor correctly represent what the input says?
2. Given those represented facts, does the proof rule justify the conclusion?

Lean can help formalize the second. It cannot automatically establish that a parser interpreted natural language correctly.

Therefore:
- Every evidence leaf must point to the original source text/span or typed input field.
- Unknown must remain distinct from false.
- Explicit negation must remain distinct from absence.
- Contradictory evidence must be preserved with provenance.
- Closed-world inference must be enabled only by an explicit scope contract.
- No inference may silently upgrade an untrusted extraction into a verified fact about the external world.

## 5. Where Lean should fit

**Do not add Lean to the production request path.** The first code-first implementation should be Rust-only.

If the rule registry becomes stable, add an optional formal specification under a future formal/lean directory. Prove small, high-value properties such as:
- Soundness of selected inference constructors relative to their formal semantics.
- Transitive-closure properties only for relations declared transitive.
- Closure extensivity, monotonicity, and idempotence where applicable.
- Preservation of provenance through rule composition.
- Equivalence between the Rust verifier's accepted constructors and the formal rule definitions, using shared test vectors or generated certificates.

Lean then runs in CI or a separate verification job. It does not become a runtime dependency.

A formal proof of the Rust model requires an explicit correspondence between the formal specification and the implementation. Merely proving a similar Lean theorem does not verify arbitrary Rust code. Start with property tests and shared golden certificates; pursue a verified correspondence only if it is worth the maintenance cost.

## 6. What not to import

- Do not implement a general dependent type theory.
- Do not add tactic macros or arbitrary user-defined proof scripts to the runtime.
- Do not call a heuristic planner a kernel.
- Do not claim the whole decision is formally verified when only an inference step is checked.
- Do not let proof search become unbounded.
- Do not introduce a classical closed-world assumption by default.
- Do not treat every relation as transitive or every contradiction as resolvable.

The target is a small, auditable proof checker for OpenCodifier's declared decision domains—not Lean inside OpenCodifier.
