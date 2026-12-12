//! Deterministic text rendering of latent worlds.
//!
//! The same world is used by both evaluation tracks: the typed record for
//! inference-only evaluation and this text for end-to-end evaluation. The
//! renderer never consults the production grammar and never drops a sentence
//! because the production parser could not read it: parser failure is a
//! benchmark outcome, not a generation filter.

use serde::{Deserialize, Serialize};

use crate::world::{Constraint, Fact, Polarity, Scenario};

/// Byte span of one rendered fact sentence in the state text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpanFact {
    /// Evidence id of the fact.
    pub fact_id: String,
    /// Inclusive byte offset of the sentence start.
    pub start: usize,
    /// Exclusive byte offset of the sentence end.
    pub end: usize,
}

/// A rendered scenario.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rendered {
    /// State text, sentences joined by `. `.
    pub state_text: String,
    /// Byte spans of every fact sentence, in text order.
    pub fact_spans: Vec<SpanFact>,
}

fn predicate_words(predicate: &str) -> String {
    predicate.replace('_', " ")
}

/// One fact as a sentence (no trailing period).
#[must_use]
pub fn fact_sentence(fact: &Fact) -> String {
    let p = predicate_words(&fact.atom.predicate);
    match fact.polarity {
        Polarity::Positive => {
            if fact.atom.predicate == "depends_on" {
                format!("{} depends on {}", fact.atom.subject, fact.atom.object)
            } else {
                format!("{} {p} {}", fact.atom.subject, fact.atom.object)
            }
        }
        Polarity::Negative => {
            if fact.atom.predicate == "depends_on" {
                format!(
                    "{} does not depend on {}",
                    fact.atom.subject, fact.atom.object
                )
            } else {
                format!(
                    "it is not the case that {} {p} {}",
                    fact.atom.subject, fact.atom.object
                )
            }
        }
    }
}

fn rule_sentence(rule: &crate::world::HornRule) -> String {
    let premises: Vec<String> = rule
        .premises
        .iter()
        .map(|a| format!("{} {} {}", a.subject, predicate_words(&a.predicate), a.object))
        .collect();
    format!(
        "if {} then {} {} {}",
        premises.join(" and "),
        rule.conclusion.subject,
        predicate_words(&rule.conclusion.predicate),
        rule.conclusion.object
    )
}

fn constraint_sentence(constraint: &Constraint) -> String {
    match constraint {
        Constraint::Allowed { var, values } => {
            format!("{var} is one of {}", values.join(", "))
        }
        Constraint::Forbidden { var, values } => {
            format!("{var} is not {}", values.join(", "))
        }
        Constraint::NotEqual { a, b } => format!("{a} and {b} differ"),
        Constraint::Requires {
            if_var,
            if_value,
            then_var,
            then_value,
        } => format!("if {if_var} is {if_value} then {then_var} is {then_value}"),
    }
}

/// Renders a scenario's world into state text with fact spans.
#[must_use]
pub fn render(scenario: &Scenario) -> Rendered {
    let world = &scenario.world;
    let mut sentences: Vec<(Option<String>, String)> = Vec::new();
    for fact in &world.facts {
        sentences.push((Some(fact.id.clone()), fact_sentence(fact)));
    }
    for rule in &world.rules {
        sentences.push((None, rule_sentence(rule)));
    }
    for (var, domain) in &world.variables {
        sentences.push((None, format!("{var} can be {}", domain.join(", "))));
    }
    for constraint in &world.constraints {
        sentences.push((None, constraint_sentence(constraint)));
    }

    let mut state_text = String::new();
    let mut fact_spans = Vec::new();
    for (i, (fact_id, sentence)) in sentences.iter().enumerate() {
        if i > 0 {
            state_text.push_str(". ");
        }
        let start = state_text.len();
        state_text.push_str(sentence);
        let end = state_text.len();
        if let Some(id) = fact_id {
            fact_spans.push(SpanFact {
                fact_id: id.clone(),
                start,
                end,
            });
        }
    }
    if !sentences.is_empty() {
        state_text.push('.');
    }
    Rendered {
        state_text,
        fact_spans,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::{Atom, Fact, Polarity, Question, Query, Scenario, World};

    fn one_fact_scenario(subject: &str) -> Scenario {
        let mut world = World::new();
        world.entities = vec![subject.to_string(), "b".into()];
        world.facts = vec![Fact {
            id: "f0".into(),
            atom: Atom::new(subject, "depends_on", "b"),
            polarity: Polarity::Positive,
        }];
        Scenario {
            world,
            question: Question {
                text: "q".into(),
                query: Query::Reachable {
                    predicate: "depends_on".into(),
                    source: subject.into(),
                },
                candidates: vec![],
            },
        }
    }

    #[test]
    fn spans_slice_the_exact_sentence() {
        let s = one_fact_scenario("billing");
        let r = render(&s);
        assert_eq!(r.state_text, "billing depends on b.");
        let span = &r.fact_spans[0];
        assert_eq!(&r.state_text[span.start..span.end], "billing depends on b");
    }

    #[test]
    fn spans_are_utf8_boundaries() {
        let s = one_fact_scenario("café");
        let r = render(&s);
        for span in &r.fact_spans {
            // Slicing panics if the offsets are not char boundaries.
            let slice = &r.state_text[span.start..span.end];
            assert_eq!(slice, "café depends on b");
        }
    }

    #[test]
    fn negative_and_other_predicates_render() {
        let f = Fact {
            id: "f0".into(),
            atom: Atom::new("a", "supports", "b"),
            polarity: Polarity::Negative,
        };
        assert_eq!(fact_sentence(&f), "it is not the case that a supports b");
    }
}
