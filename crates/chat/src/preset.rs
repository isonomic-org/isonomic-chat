// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Chat's own presets: the engine's `chat` with room for a longer reply, a
//! day to answer an approval, and the person's instructions for every chat.
//! One is for models on this computer, which read little at once, and one
//! for hosted models. Each project has two more, with its own instructions
//! after the person's. The kit keeps them and gives them to the engine
//! ([`KeptPresets`](conversation_sdk::KeptPresets)); this is what is in them.

use conversation_host::HostError;
use conversation_sdk::{Drafts, PresetDraft};
use futures::FutureExt as _;
use std::rc::Rc;
use toml_edit::{ArrayOfTables, DocumentMut, Item, Table, value};

use crate::settings::Told;
use crate::store::Store;
use crate::store::projects::Project;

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

/// The most characters a project's name, line and instructions may have.
pub const PROJECT_NAME_LIMIT: usize = 80;
/// See [`PROJECT_NAME_LIMIT`].
pub const PROJECT_ABOUT_LIMIT: usize = 220;
/// See [`PROJECT_NAME_LIMIT`].
pub const PROJECT_INSTRUCTIONS_LIMIT: usize = 1_300;
/// The most tokens of a chat a local model reads for its project.
pub const LOCAL_PROJECT: usize = 400;

/// The longest reply, in tokens, on each kind of model.
const LOCAL_REPLY: i64 = 2_048;
const HOSTED_REPLY: i64 = 4_096;
/// How long an approval waits for the person: a day.
const APPROVAL_TIMEOUT_MS: i64 = 86_400_000;

/// When to make an artifact. Short: a local model reads it with every
/// message.
const ARTIFACTS: &str = "Put a document, code, a table or a page longer than about 15 lines that \
     the person will keep in make_artifact, not in the reply. Change it with change_artifact and \
     its id: never make a second one. The person can change it by hand: use read_artifact again \
     before you talk about it. Do not repeat its text in the reply.";

const INSTRUCTIONS_LEAD: &str = "The person wrote these instructions for every chat. Follow them \
     unless a message asks for something else.\n\n";

const PROJECT_LEAD: &str = "The person wrote these instructions for this project's chats. Follow \
     them unless a message asks for something else, also where the instructions for every chat \
     say otherwise.\n\n";

/// Roughly how many tokens `text` is: one for every four bytes, so a
/// script that takes more bytes a letter counts for more, as it does for a
/// model.
pub fn tokens(text: &str) -> usize {
    text.len().div_ceil(4)
}

/// The part of the instructions a local model reads: all of them, or as
/// many whole words as fit.
pub fn local_part(instructions: &str) -> &str {
    first_tokens(instructions, LOCAL_INSTRUCTIONS)
}

fn first_tokens(text: &str, limit: usize) -> &str {
    let text = text.trim();
    if tokens(text) <= limit {
        return text;
    }
    let end = text.floor_char_boundary(limit * 4);
    let part = &text[..end];
    // Between letters when the last space is far back, as in a script
    // written without them.
    let space = part.rfind(char::is_whitespace);
    let whole = space.filter(|at| end - at < 80).unwrap_or(end);
    part[..whole].trim_end()
}

/// The preset a new chat in the project `id` asks for: its local one.
pub fn of_project(id: &str) -> String {
    let short: String = id.chars().take(12).collect();
    format!("{LOCAL}-p-{short}")
}

/// What a chat in `project` is told of it.
fn told(project: &Project) -> String {
    let mut told = format!("This chat is in the person's project \"{}\".", project.name);
    if !project.about.is_empty() {
        told += &format!(" They describe it so: {}", project.about);
    }
    let instructions = project.instructions.trim();
    if !instructions.is_empty() {
        told += &format!("\n\n{PROJECT_LEAD}{instructions}");
    }
    told
}

/// Whether a local model reads all a chat in `project` is told of it.
pub fn local_reads_all(project: &Project) -> bool {
    tokens(told(project).trim()) <= LOCAL_PROJECT
}

/// Chat's presets from the text of the engine's `chat`, the person's
/// instructions and their projects. An archived project begins no chat, so
/// it has none.
pub fn derive(
    base: &str,
    instructions: &str,
    projects: &[Project],
) -> Result<Vec<PresetDraft>, HostError> {
    let mut drafts = pair(base, instructions, None)?.to_vec();
    for project in projects.iter().filter(|project| !project.archived) {
        drafts.extend(pair(base, instructions, Some(project))?);
    }
    Ok(drafts)
}

/// The preset for models on this computer and the one for hosted models,
/// for the chats in `project`, or for those in none.
fn pair(
    base: &str,
    instructions: &str,
    project: Option<&Project>,
) -> Result<[PresetDraft; 2], HostError> {
    let asked_as = project.map(|project| of_project(&project.id));
    let local = asked_as.clone().unwrap_or_else(|| LOCAL.to_owned());
    let hosted = (asked_as.as_ref()).map_or_else(|| HOSTED.to_owned(), |id| format!("{id}-h"));
    let told = project.map(told).unwrap_or_default();
    let preset = |id: &str, hosted: bool, reply: i64, instructions: &str, project: &str| {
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
        if !project.is_empty() {
            sections.push(("project", project.to_owned()));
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
            asked_as: asked_as.clone(),
        })
    };
    let (all, part) = (instructions.trim(), local_part(instructions));
    let cut = first_tokens(&told, LOCAL_PROJECT);
    Ok([
        preset(&local, false, LOCAL_REPLY, part, cut)?,
        preset(&hosted, true, HOSTED_REPLY, all, &told)?,
    ])
}

fn table<'a>(preset: &'a mut DocumentMut, name: &str) -> &'a mut Table {
    let item = preset.entry(name).or_insert(Item::Table(Table::new()));
    if !item.is_table() {
        *item = Item::Table(Table::new());
    }
    item.as_table_mut().expect("set to a table above")
}

/// Chat's presets with the instructions in `told` and the projects `store`
/// holds when they are asked for. Until it is known what an earlier Chat kept in
/// its own table, the instructions there count.
pub fn drafts(store: Rc<dyn Store>, told: Told) -> Drafts {
    Rc::new(move |base| {
        let (store, projects) = (store.clone(), store.projects().all());
        let told = told.clone();
        async move {
            let kept = told.borrow().clone();
            let told = match kept {
                Some(told) => told,
                None => {
                    let old = store.old_settings().await?;
                    old.map(|old| old.instructions).unwrap_or_default()
                }
            };
            // The database takes no zero characters.
            derive(&base, &told.replace('\0', ""), &projects.await?)
        }
        .boxed_local()
    })
}
