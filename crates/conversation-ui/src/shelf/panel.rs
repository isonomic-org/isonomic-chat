// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The panel: one artifact at a version, with its other versions, to
//! copy, save as a file or bring back.

use conversation_host::kept::{ArtifactKind, KeptArtifact, KeptVersion, Made};
use std::rc::Rc;
use ui::component::button::Button;
use ui::component::empty::{Empty, EmptyDescription, EmptyHeader};
use ui::component::text::TextView;
use ui::extra::artifact_panel::{ArtifactPanel, ArtifactVersion};
use ui::extra::code_block::CodeBlock;
use ui::prelude::*;
use ui::{AnyElement, App, ElementId, Entity, SharedString, TestSupportExt as _, Window, div};

use super::editing;
use super::{ArtifactShelf, ShelfCopy, ShelfEvent, Text};
use crate::contained::Contained as _;
use crate::metrics;

/// What a call made, drawn from the shelf, which reads it when it is first
/// drawn.
#[derive(IntoElement)]
pub(super) struct Panel {
    pub(super) id: ElementId,
    pub(super) made: Made,
    pub(super) shelf: Entity<ArtifactShelf>,
}

impl RenderOnce for Panel {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self { id, made, shelf } = self;
        shelf.update(cx, |shelf, cx| {
            shelf.want(&made, cx);
            shelf.catch_up(&made.id, window, cx);
        });
        let state = shelf.read(cx);
        let copy = state.copy.clone();
        let Some(opened) = state.opened.get(&made.id) else {
            return div().into_any_element();
        };
        // What the person is writing stays in sight.
        if opened.gone && opened.editing.is_none() {
            return says(copy.gone.clone(), None);
        }
        let again = opened.failed.then(|| {
            let (shelf, id) = (shelf.clone(), made.id.clone());
            let button = Button::new("artifact-again").label(copy.try_again.clone());
            button.on_click(move |_, _, cx| shelf.update(cx, |shelf, cx| shelf.read(&id, cx)))
        });
        let Some((artifact, versions)) = &opened.read else {
            return match again {
                Some(again) => says(copy.failed.clone(), Some(again.into_any_element())),
                None => says(copy.loading.clone(), None),
            };
        };
        let newest = || opened.bodies.get(&artifact.latest).cloned();
        // In the trash nothing is written: what was not kept waits there.
        let writes = !artifact.trashed || opened.gone;
        if let Some(editing) = opened.editing.as_ref().filter(|_| writes) {
            let other = editing.has_other(artifact).then(newest);
            let other = other.flatten().map(|body| {
                let id = SharedString::from(format!("{}-other", artifact.id));
                let sort = (None, Rc::new(|_, _: &mut App| {}) as OnSort);
                draw(artifact, id.into(), &body, &sort)
            });
            return editing::draw(&shelf, artifact, editing, &copy, other, window, cx);
        }
        let at = |shown: u32| versions.iter().position(|v| v.version == shown);
        let shown = opened.shown().and_then(at);
        let body = |version: &KeptVersion| opened.bodies.get(&version.version).cloned();
        let mut panel = ArtifactPanel::new(
            id,
            artifact.title.clone(),
            file_name(&artifact.title, artifact.kind, artifact.language.as_deref()),
        )
        .kind(copy.kind(artifact.kind))
        .min_height(metrics::artifact_height());
        for version in versions {
            let on_sort = {
                let (shelf, id) = (shelf.clone(), made.id.clone());
                move |column, cx: &mut App| {
                    shelf.update(cx, |shelf, cx| shelf.sort(&id, column, cx))
                }
            };
            let sort = (opened.sort, Rc::new(on_sort) as OnSort);
            panel = panel.version(face(artifact, version, body(version), sort, &copy));
        }
        if let Some(shown) = shown {
            panel = panel.selected_version(shown);
        }
        let numbers: Rc<Vec<u32>> = Rc::new(versions.iter().map(|v| v.version).collect());
        let act = |act: fn(&mut ArtifactShelf, &str, u32, &mut Context<ArtifactShelf>)| {
            let (shelf, id, numbers) = (shelf.clone(), made.id.clone(), numbers.clone());
            move |index: usize, _: &mut Window, cx: &mut App| {
                if let Some(version) = numbers.get(index).copied() {
                    shelf.update(cx, |shelf, cx| act(shelf, &id, version, cx));
                }
            }
        };
        let (close, save) = (shelf.clone(), shelf.clone());
        let trashed = artifact.trashed;
        let panel = panel
            .on_version_change(act(|shelf, id, version, cx| {
                shelf.pick(id, Some(version), cx)
            }))
            .when(!trashed, |panel| {
                panel.on_restore(act(|shelf, id, version, cx| shelf.restore(id, version, cx)))
            })
            .on_download(move |file, _, cx| {
                // Nothing to save before the text is there.
                if file.source.is_empty() {
                    return;
                }
                let event = ShelfEvent::Save {
                    file_name: file.file_name.clone(),
                    text: file.source.clone(),
                };
                save.update(cx, |_, cx| cx.emit(event));
            })
            .on_close(move |_, cx| close.update(cx, |_, cx| cx.emit(ShelfEvent::Close)));
        // The panel has no place for it: over the panel's own actions.
        let newest = shown.is_none_or(|at| versions[at].version == artifact.latest);
        let edit =
            (!trashed && newest && opened.bodies.contains_key(&artifact.latest)).then(|| {
                let (shelf, id) = (shelf.clone(), made.id.clone());
                let button = Button::new("artifact-edit")
                    .label(copy.edit.clone())
                    .track_focus(&state.button);
                let button = button.on_click(move |_, window, cx| {
                    shelf.update(cx, |shelf, cx| shelf.edit(&id, window, cx));
                });
                div().flex().justify_end().pb_2().child(button)
            });
        let failed = again.map(|again| says(copy.failed.clone(), Some(again.into_any_element())));
        // In the trash it can be read, and taken out to go on with.
        let unsaved = opened.editing.as_ref().is_some_and(|e| e.unkept(cx));
        let (name, said) = match unsaved {
            true => ("artifact-unsaved", copy.trashed_unsaved.clone()),
            false => ("artifact-trashed", copy.trashed.clone()),
        };
        let trashed = trashed.then(|| {
            let (shelf, id) = (shelf.clone(), made.id.clone());
            let button = Button::new("artifact-untrash").label(copy.untrash.clone());
            let button = button.on_click(move |_, _, cx| {
                shelf.update(cx, |shelf, cx| shelf.untrash(&id, cx));
            });
            div()
                .flex()
                .items_center()
                .justify_between()
                .pb_2()
                .gap_2()
                .child(div().id(name).min_w_0().child(said).test_support())
                .child(button)
        });
        div()
            .w_full()
            .children(failed)
            .children(trashed)
            .children(edit)
            .child(panel)
            .into_any_element()
    }
}

/// A line in the panel's place, with a button under it.
fn says(words: SharedString, button: Option<AnyElement>) -> AnyElement {
    let header = EmptyHeader::new().description(EmptyDescription::new().child(words.clone()));
    div()
        .id("artifact-says")
        .w_full()
        .child(Empty::new().header(header))
        .children(button.map(|button| div().flex().justify_center().child(button)))
        .test_support()
        .into_any_element()
}

type OnSort = Rc<dyn Fn(usize, &mut App)>;

/// One version as the panel has it. Only a text that was read is drawn.
fn face(
    artifact: &KeptArtifact,
    version: &KeptVersion,
    body: Option<Text>,
    (sort, on_sort): (Option<(usize, bool)>, OnSort),
    copy: &ShelfCopy,
) -> ArtifactVersion {
    let label = format!("v{}", version.version);
    let Some(body) = body else {
        let loading = copy.loading.clone();
        return ArtifactVersion::new(label, "").preview(move |_, _| says(loading.clone(), None));
    };
    let id: ElementId = SharedString::from(format!("{}-{label}", artifact.id)).into();
    let artifact = artifact.clone();
    let mut face = ArtifactVersion::new(label, body.text.clone());
    if let Some(note) = &version.note {
        face = face.note(note.clone());
    }
    let sort = (sort, on_sort);
    face.preview(move |_, _| {
        let drawn = draw(&artifact, id.clone(), &body, &sort);
        // From the top, however tall: the panel centres what it is given.
        div()
            .w_full()
            .min_w_0()
            .self_start()
            .child(drawn)
            .into_any_element()
    })
}

/// The text of a version as what it is.
fn draw(
    artifact: &KeptArtifact,
    id: ElementId,
    Text { text, sheet }: &Text,
    (sort, on_sort): &(Option<(usize, bool)>, OnSort),
) -> AnyElement {
    match artifact.kind {
        ArtifactKind::Document => TextView::markdown(id, text.clone())
            .selectable(true)
            .contained()
            .into_any_element(),
        ArtifactKind::Table => match sheet {
            Some(sheet) => {
                let on_sort = on_sort.clone();
                sheet.draw(id, *sort, move |column, _, cx| on_sort(column, cx))
            }
            None => code(id, text, None),
        },
        ArtifactKind::Code => code(id, text, artifact.language.as_deref()),
        // Shown as text: nothing the model writes is run.
        ArtifactKind::Page => code(id, text, Some("html")),
    }
}

fn code(id: ElementId, body: &SharedString, language: Option<&str>) -> AnyElement {
    let mut block = CodeBlock::new(id, body.clone()).line_numbers(true);
    if let Some(language) = language {
        block = block.language(language.to_owned());
    }
    block.into_any_element()
}

/// A name for its file: the title, without what a file name cannot have.
pub(super) fn file_name(title: &str, kind: ArtifactKind, language: Option<&str>) -> String {
    let safe = |c: char| match c {
        '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '-',
        c if c.is_control() => ' ',
        c => c,
    };
    let name: String = title.chars().map(safe).take(80).collect();
    // A file system takes 255 bytes at most.
    let name = &name[..name.floor_char_boundary(200)];
    let name = name.trim().trim_matches('.').trim();
    let name = if name.is_empty() { "Untitled" } else { name };
    let ending = match kind {
        ArtifactKind::Document => "md",
        ArtifactKind::Table => "csv",
        ArtifactKind::Page => "html",
        ArtifactKind::Code => ending(language.unwrap_or_default()),
    };
    match name.to_lowercase().ends_with(&format!(".{ending}")) {
        true => name.to_owned(),
        false => format!("{name}.{ending}"),
    }
}

fn ending(language: &str) -> &'static str {
    match language.trim().to_lowercase().as_str() {
        "rust" | "rs" => "rs",
        "python" | "py" => "py",
        "javascript" | "js" => "js",
        "typescript" | "ts" => "ts",
        "tsx" => "tsx",
        "jsx" => "jsx",
        "bash" | "shell" | "sh" | "zsh" => "sh",
        "json" => "json",
        "yaml" | "yml" => "yaml",
        "toml" => "toml",
        "sql" => "sql",
        "css" => "css",
        "html" => "html",
        "swift" => "swift",
        "go" | "golang" => "go",
        "java" => "java",
        "kotlin" => "kt",
        "ruby" | "rb" => "rb",
        "c" => "c",
        "c++" | "cpp" => "cpp",
        "c#" | "csharp" => "cs",
        "php" => "php",
        "r" => "r",
        _ => "txt",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_is_named_after_the_title() {
        let name = |title, kind, language| file_name(title, kind, language);
        assert_eq!(
            name("Launch plan", ArtifactKind::Document, None),
            "Launch plan.md"
        );
        assert_eq!(name("a/b: c", ArtifactKind::Table, None), "a-b- c.csv");
        assert_eq!(
            name("merge.py", ArtifactKind::Code, Some("Python")),
            "merge.py"
        );
        assert_eq!(name("..", ArtifactKind::Page, None), "Untitled.html");
        let faces = "\u{1f600}".repeat(90);
        let long = file_name(&faces, ArtifactKind::Document, None);
        assert_eq!(long.len(), 203);
        assert_eq!(name("\u{5e9}", ArtifactKind::Code, None), "\u{5e9}.txt");
    }
}
