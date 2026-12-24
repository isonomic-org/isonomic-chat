// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Chat's own presets: the engine's `chat` with room for a longer reply, a
//! day to answer an approval, and the person's instructions for every chat.
//! One is for models on this computer, which read little at once, and one
//! for hosted models. The kit keeps them and gives them to the engine
//! ([`KeptPresets`](conversation_sdk::KeptPresets)); this is what is in them.

use conversation_host::HostError;
use conversation_sdk::{Drafts, PresetDraft};
use futures::FutureExt as _;
use std::rc::Rc;
use toml_edit::{ArrayOfTables, DocumentMut, Item, Table, value};

use crate::store::Store;

/// The engine's preset Chat's are derived from.
pub const BASE: &str = "chat";
/// The preset of chats on a model on this computer.
pub const LOCAL: &str = "isonomic-chat";
/// The preset of chats on a hosted model.
pub const HOSTED: &str = "isonomic-chat-h";

/// The most characters the person's instructions may have.
pub const INSTRUCTIONS_LIMIT: usize = 1_500;
/// The most tokens of a chat a local model reads for them.
pub const LOCAL_INSTRUCTIONS: usize = 400;

/// The longest reply, in tokens, on each kind of model.
const LOCAL_REPLY: i64 = 2_048;
const HOSTED_REPLY: i64 = 4_096;
/// How long an approval waits for the person: a day.
const APPROVAL_TIMEOUT_MS: i64 = 86_400_000;

/// When to make an artifact. Short: a local model reads it with every
/// message.
const ARTIFACTS: &str = "Put a document, code, a table or a page longer than about 15 lines that \
     the person will keep in make_artifact, not in the reply. Change it with change_artifact and \
     its id: never make a second one. Do not repeat its text in the reply.";

const INSTRUCTIONS_LEAD: &str = "The person wrote these instructions for every chat. Follow them \
     unless a message asks for something else.\n\n";

/// Roughly how many tokens `text` is: one for every four bytes, so a
/// script that takes more bytes a letter counts for more, as it does for a
/// model.
pub fn tokens(text: &str) -> usize {
    text.len().div_ceil(4)
}

/// The part of the instructions a local model reads: all of them, or as
/// many whole words as fit.
pub fn local_part(instructions: &str) -> &str {
    let text = instructions.trim();
    if tokens(text) <= LOCAL_INSTRUCTIONS {
        return text;
    }
    let end = text.floor_char_boundary(LOCAL_INSTRUCTIONS * 4);
    let part = &text[..end];
    // Between letters when the last space is far back, as in a script
    // written without them.
    let space = part.rfind(char::is_whitespace);
    let whole = space.filter(|at| end - at < 80).unwrap_or(end);
    part[..whole].trim_end()
}

/// Chat's presets from the text of the engine's `chat` and the person's
/// instructions.
pub fn derive(base: &str, instructions: &str) -> Result<Vec<PresetDraft>, HostError> {
    let preset = |id: &str, hosted: bool, reply: i64, instructions: &str| {
        let mut preset: DocumentMut = base.parse().map_err(|error: toml_edit::TomlError| {
            HostError::new("invalid_preset", error.message().to_owned())
        })?;
        preset["id"] = value(id);
        table(&mut preset, "model").insert("max_output_tokens", value(reply));
        table(&mut preset, "policy").insert("approval_timeout_ms", value(APPROVAL_TIMEOUT_MS));
        let mut sections = vec![("artifacts", ARTIFACTS.to_owned())];
        if !instructions.is_empty() {
            sections.push(("person", format!("{INSTRUCTIONS_LEAD}{instructions}")));
        }
        let prompt = preset
            .entry("prompt")
            .or_insert(Item::ArrayOfTables(ArrayOfTables::new()));
        let Some(prompt) = prompt.as_array_of_tables_mut() else {
            return Err(HostError::new(
                "invalid_preset",
                "`prompt` is not a list of sections",
            ));
        };
        for (id, text) in sections {
            let mut section = Table::new();
            section.insert("id", value(id));
            section.insert("text", value(text));
            prompt.push(section);
        }
        Ok(PresetDraft {
            id: id.to_owned(),
            text: preset.to_string(),
            hosted,
        })
    };
    Ok(vec![
        preset(LOCAL, false, LOCAL_REPLY, local_part(instructions))?,
        preset(HOSTED, true, HOSTED_REPLY, instructions.trim())?,
    ])
}

fn table<'a>(preset: &'a mut DocumentMut, name: &str) -> &'a mut Table {
    let item = preset.entry(name).or_insert(Item::Table(Table::new()));
    if !item.is_table() {
        *item = Item::Table(Table::new());
    }
    item.as_table_mut().expect("set to a table above")
}

/// Chat's presets with the instructions `store` holds when they are asked
/// for.
pub fn drafts(store: Rc<dyn Store>) -> Drafts {
    Rc::new(move |base| {
        let settings = store.settings();
        async move { derive(&base, &settings.await?.instructions) }.boxed_local()
    })
}
