// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The plain question card: what `ask_user` shows, and what an ask tool
//! falls back to when no binding can draw it. What the person does on it
//! becomes a reply the ask's own answer schema takes; anything else is no
//! answer, and is never sent.

use crate::ConversationCopy;
use conversation_model::schema::Value;
use conversation_model::schema::ask::validate_answer;
use conversation_model::{Ask, Reply};
use ui::SharedString;
use ui::extra::question_card::{Question, QuestionAnswer, QuestionOption};

/// `ask_review`'s decisions, as its answer schema names them.
const APPROVE: &str = "approve";
const REJECT: &str = "reject";

/// The draft an `ask_review` call holds, if there is one to show.
fn draft(ask: &Ask) -> Option<&str> {
    let draft = ask.input.get("draft").and_then(Value::as_str)?;
    (!draft.trim().is_empty()).then_some(draft)
}

fn is_review(ask: &Ask) -> bool {
    ask.tool.as_deref() == Some("ask_review")
}

/// The option that answers with the person's own words once more.
const AGAIN: &str = "own-words-again";

/// That option's id: never one of the ask's own choices.
fn again_id(ask: &Ask) -> String {
    let mut id = AGAIN.to_owned();
    while ask.choices.iter().any(|choice| choice.id == id) {
        id.push('+');
    }
    id
}

/// What the person said on the card, their own words kept in `kept` for as
/// long as the ask is open: the card's field lets go of them, and takes
/// none back, so after a refusal they are offered as an option.
pub(super) fn said(
    ask: &Ask,
    answer: &QuestionAnswer,
    kept: Option<&mut Option<SharedString>>,
) -> QuestionAnswer {
    match (answer, kept) {
        (QuestionAnswer::Text(text), Some(kept)) => *kept = Some(text.clone()),
        (QuestionAnswer::Option(id), Some(Some(words))) if id.as_ref() == again_id(ask) => {
            return QuestionAnswer::Text(words.clone());
        }
        _ => {}
    }
    answer.clone()
}

/// The question the plain card asks for `ask`, with the person's `words`
/// offered again when an answer with them was refused. A review shows its draft
/// with Approve and Reject; without a draft to read, nothing can be
/// approved.
pub(super) fn question(
    ask: &Ask,
    words: Option<&SharedString>,
    copy: &ConversationCopy,
) -> Question {
    let question = asked(ask, copy);
    // Last, so the choices keep their numbers. A question of several
    // choices ticks a row rather than answering with it, and keeps its
    // field: the words are written there again.
    match words {
        Some(words) if !ask.multiple => question.option(
            QuestionOption::new(again_id(ask), words.clone()).summary(copy.answer_again.clone()),
        ),
        _ => question,
    }
}

fn asked(ask: &Ask, copy: &ConversationCopy) -> Question {
    let mut question = Question::new(ask.id.as_str().to_owned(), ask.prompt.clone());
    if is_review(ask) {
        if let Some(draft) = draft(ask) {
            question = question
                .fact(copy.review_draft.clone(), draft.to_owned())
                .option(QuestionOption::new(APPROVE, copy.review_approve.clone()));
        }
        return question.option(QuestionOption::new(REJECT, copy.review_reject.clone()));
    }
    for choice in &ask.choices {
        question = question.option(QuestionOption::new(choice.id.clone(), choice.label.clone()));
    }
    // An ask tool's card takes words; `ask_user` says whether it takes
    // several choices, and whether it takes the person's own words.
    match ask.tool {
        Some(_) => question,
        // The field is kept off the ask's own choices, not the row that
        // offers words again, and several choices need choices to tick.
        None => question
            .multiple(ask.multiple && !ask.choices.is_empty())
            .own_words(ask.free_text || ask.choices.is_empty()),
    }
}

/// The person's reply for what the card reports; `None` when it is not a
/// clear answer, which is never sent.
pub(super) fn reply_for(ask: &Ask, answer: &QuestionAnswer) -> Option<Reply> {
    let words = match answer {
        QuestionAnswer::Text(text) if !text.trim().is_empty() => Some(text.trim().to_owned()),
        _ => None,
    };
    if let Some(tool) = ask.tool.as_deref() {
        let values = match answer {
            _ if is_review(ask) => review_values(ask, answer, words)?,
            _ => Value::object([("text", Value::String(words?))]),
        };
        let reply = Reply::Given(values);
        // Only what the ask's own answer schema takes goes back.
        return validate_answer(tool, &reply.envelope()?)
            .is_ok()
            .then_some(reply);
    }
    match answer {
        QuestionAnswer::Option(id) => ask
            .choices
            .iter()
            .any(|choice| choice.id == id.as_ref())
            .then(|| Reply::Answered {
                selected: vec![id.to_string()],
                text: None,
            }),
        // Several choices, only where the ask takes several, and only
        // those it offered.
        QuestionAnswer::Options(ids) => {
            let offered = |id: &SharedString| ask.choices.iter().any(|c| c.id == id.as_ref());
            (ask.multiple && !ids.is_empty() && ids.iter().all(offered)).then(|| Reply::Answered {
                selected: ids.iter().map(ToString::to_string).collect(),
                text: None,
            })
        }
        // Words, only where the ask takes them.
        QuestionAnswer::Text(_) if !ask.free_text && !ask.choices.is_empty() => None,
        // An ask never decides an approval, and empty words are no answer.
        _ => words.map(|text| Reply::Answered {
            selected: Vec::new(),
            text: Some(text),
        }),
    }
}

/// A review's decision. Approve needs a draft the card showed. The
/// person's own words approve nothing: the draft goes back rejected, with
/// what they said about it.
fn review_values(ask: &Ask, answer: &QuestionAnswer, words: Option<String>) -> Option<Value> {
    let decision = match answer {
        QuestionAnswer::Option(id) if id.as_ref() == APPROVE => draft(ask).map(|_| APPROVE)?,
        QuestionAnswer::Option(id) if id.as_ref() == REJECT => REJECT,
        _ => words.as_ref().map(|_| REJECT)?,
    };
    let mut values = vec![("decision", Value::String(decision.to_owned()))];
    values.extend(words.map(|text| ("text", Value::String(text))));
    Some(Value::object(values))
}

#[cfg(test)]
mod tests {
    use super::{AGAIN, again_id, question, reply_for, said};
    use crate::ConversationCopy;
    use conversation_model::schema::ask::{ASK_SPECS, validate_answer};
    use conversation_model::schema::{QuestionId, Value};
    use conversation_model::{Ask, AskChoice, AskState, Reply};
    use ui::SharedString;
    use ui::extra::question_card::QuestionAnswer;

    fn ask() -> Ask {
        Ask {
            id: QuestionId::new("q1"),
            call: None,
            tool: None,
            input: Value::Null,
            prompt: "Which room?".into(),
            choices: vec![AskChoice {
                id: "a".into(),
                label: "The small one".into(),
            }],
            multiple: false,
            free_text: true,
            state: AskState::Open,
            no_answer: None,
        }
    }

    fn tool(name: &str, input: Value) -> Ask {
        Ask {
            tool: Some(name.into()),
            input,
            choices: Vec::new(),
            ..ask()
        }
    }

    fn values(reply: Option<Reply>) -> String {
        match reply {
            Some(Reply::Given(values)) => serde_json::to_string(&values).unwrap(),
            other => panic!("no values: {other:?}"),
        }
    }

    #[test]
    fn a_choice_is_never_taken_for_the_words_offered_again() {
        let mut ask = ask();
        ask.choices[0].id = AGAIN.into();
        let choice = QuestionAnswer::Option(AGAIN.into());
        let words = QuestionAnswer::Text("The attic".into());
        let mut kept = Some("The attic".into());
        assert_eq!(said(&ask, &choice, Some(&mut kept)), choice);
        let again = QuestionAnswer::Option(again_id(&ask).into());
        assert_eq!(said(&ask, &again, Some(&mut kept)), words);
    }

    #[test]
    fn only_a_clear_answer_is_sent() {
        let ask = ask();
        assert_eq!(
            reply_for(&ask, &QuestionAnswer::Option("a".into())),
            Some(Reply::Answered {
                selected: vec!["a".into()],
                text: None
            })
        );
        assert_eq!(
            reply_for(&ask, &QuestionAnswer::Text("  the big one ".into())),
            Some(Reply::Answered {
                selected: Vec::new(),
                text: Some("the big one".into())
            })
        );
        // A choice it never offered, empty words, and an approval are not
        // answers.
        assert_eq!(reply_for(&ask, &QuestionAnswer::Option("z".into())), None);
        assert_eq!(reply_for(&ask, &QuestionAnswer::Text("   ".into())), None);
        assert_eq!(reply_for(&ask, &QuestionAnswer::Approve), None);
        assert_eq!(reply_for(&ask, &QuestionAnswer::Decline), None);
    }

    #[test]
    fn several_choices_and_own_words_go_only_where_the_ask_takes_them() {
        let mut ask = ask();
        ask.choices.push(AskChoice {
            id: "b".into(),
            label: "The big one".into(),
        });
        let both = QuestionAnswer::Options(vec!["a".into(), "b".into()]);
        assert_eq!(reply_for(&ask, &both), None, "one choice only");
        ask.multiple = true;
        assert_eq!(
            reply_for(&ask, &both),
            Some(Reply::Answered {
                selected: vec!["a".into(), "b".into()],
                text: None
            })
        );
        let unknown = QuestionAnswer::Options(vec!["a".into(), "z".into()]);
        assert_eq!(reply_for(&ask, &unknown), None);
        // Refused words are not offered as a row to tick: the field stays.
        let copy = ConversationCopy::default();
        let refused = SharedString::from("the attic");
        let again = question(&ask, Some(&refused), &copy);
        let plain = question(&ask, None, &copy);
        assert_eq!(format!("{again:?}"), format!("{plain:?}"));
        ask.free_text = false;
        let words = QuestionAnswer::Text("the attic".into());
        assert_eq!(reply_for(&ask, &words), None, "no words of their own");
    }

    #[test]
    fn words_answer_every_ask_tool_in_a_shape_its_schema_takes() {
        for spec in ASK_SPECS {
            let ask = tool(spec.name, Value::Null);
            let reply = reply_for(&ask, &QuestionAnswer::Text("in my words".into()))
                .unwrap_or_else(|| panic!("{}: no answer", spec.name));
            let envelope = reply.envelope().expect("an envelope");
            assert_eq!(validate_answer(spec.name, &envelope), Ok(()));
        }
    }

    #[test]
    fn a_review_is_approved_only_by_approve_on_a_draft_shown() {
        let input = Value::object([("draft", Value::String("Friday works.".into()))]);
        let shown = tool("ask_review", input);
        let option = |id: &str| QuestionAnswer::Option(id.to_owned().into());
        assert_eq!(
            values(reply_for(&shown, &option("approve"))),
            r#"{"decision":"approve"}"#
        );
        assert_eq!(
            values(reply_for(&shown, &option("reject"))),
            r#"{"decision":"reject"}"#
        );
        assert_eq!(
            values(reply_for(
                &shown,
                &QuestionAnswer::Text("Yes, shorter".into())
            )),
            r#"{"decision":"reject","text":"Yes, shorter"}"#
        );
        assert_eq!(reply_for(&shown, &QuestionAnswer::Approve), None);
        let blank = tool("ask_review", Value::Null);
        assert_eq!(reply_for(&blank, &option("approve")), None);
    }

    #[test]
    fn words_too_long_for_the_schema_are_not_sent() {
        let ask = tool("ask_amount", Value::Null);
        let long = QuestionAnswer::Text("x".repeat(2001).into());
        assert_eq!(reply_for(&ask, &long), None);
    }
}
