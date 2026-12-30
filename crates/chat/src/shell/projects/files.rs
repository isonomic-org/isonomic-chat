// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The files of a project: kept on its page, and read by the chats in it.
//! A new chat's first message carries their names, and on a hosted model
//! the texts that fit; the model reads the others when it needs them.

use conversation_host::files::Cut;
use conversation_host::library::{
    HOSTED_OPENING, Library, LibraryFile, LibraryStore, PlaceOf, free_name, going, metadata_only,
    named_files, opening,
};
use conversation_host::{AppTool, FileStore, HostError};
use conversation_model::Prompt;
use conversation_model::schema::{Attachment, BlobId};
use conversation_ui::{Attachments, ConversationView, FileState, FilesCopy};
use futures::FutureExt as _;
use std::rc::Rc;
use ui::component::button::{Button, ButtonVariants as _};
use ui::component::{ActiveTheme as _, Sizable as _, v_flex};
use ui::extra::media_list_row::MediaListRow;
use ui::prelude::*;
use ui::{AnyElement, Entity, ExternalPaths, SharedString, Subscription, Task};
use ui::{TestSupportExt as _, div};

use super::page::place;
use crate::copy::projects as copy;
use crate::shell::archive::forget_unsent;
use crate::shell::{Route, reads};
use crate::store::Store;
use crate::store::projects::{Project, ProjectChange};
use crate::{ChatShell, icons, metrics};

/// The tool a model reads a project's files with.
pub(in crate::shell) const READ_PROJECT_FILE: &str = "read_project_file";
const READ_WHAT: &str = "Read a file the person keeps in this chat's project, some lines at a \
     time. Without a name it lists the files. A file attached to a message is not kept here: \
     only what the message holds of it was sent.";

/// The most files a project keeps.
const MOST: usize = 200;
/// The most bytes of a chat's first message: the engine takes no more than
/// a megabyte at once, and some characters grow on the way.
const MESSAGE: usize = 700_000;

/// The files of one project, as its page shows them.
#[derive(Default)]
pub(super) struct ProjectFiles {
    /// Those kept, once read.
    kept: Option<Vec<LibraryFile>>,
    /// Those on their way, and those that could not be kept.
    adding: Option<(Entity<Attachments>, Subscription)>,
    /// How many times one was added or removed here.
    changes: u64,
    _load: Option<Task<()>>,
}

/// The tool, for every chat: it answers for the project the chat is in.
pub(in crate::shell) fn reader(
    store: Rc<dyn LibraryStore>,
    project_of: PlaceOf,
) -> Rc<dyn AppTool> {
    Library::new(store, project_of).reader(READ_PROJECT_FILE, READ_WHAT)
}

fn words() -> FilesCopy {
    FilesCopy {
        too_many: copy::TOO_MANY_FILES.into(),
        folder: copy::NO_FOLDERS.into(),
        no_chooser: copy::NO_CHOOSER.into(),
        ..FilesCopy::default()
    }
}

impl ChatShell {
    /// The files a project keeps, oldest first, once its page was opened.
    pub fn project_files(&self, project: &str) -> &[LibraryFile] {
        let files = self.projects.files.get(project);
        let kept = files.and_then(|files| files.kept.as_deref());
        kept.unwrap_or_default()
    }

    /// Read the files of the project whose page is open, and again while
    /// they cannot be read yet or were changed here meanwhile.
    pub(in crate::shell) fn load_project_files(&mut self, cx: &mut Context<Self>) {
        let (Some(backend), Route::Project(project)) = (&self.backend, &self.route) else {
            return;
        };
        let (store, project) = (backend.store.projects().files(), project.to_string());
        let id = project.clone();
        let load = cx.spawn(async move |this, cx| {
            for tries in 0.. {
                let changes = |this: &Self, _: &_| {
                    let files = this.projects.files.get(&id)?;
                    (!this.is_saving()).then_some(files.changes)
                };
                let Ok(before) = this.read_with(cx, changes) else {
                    return;
                };
                let read = named_files(&*store, &id).await;
                let done = this.update(cx, |this, cx| {
                    let still = before.is_some() && changes(this, cx) == before;
                    match read {
                        Ok(kept) if still => {
                            if let Some(files) = this.projects.files.get_mut(&id) {
                                files.kept = Some(kept);
                            }
                            this.keep_added(&id, cx);
                            cx.notify();
                            true
                        }
                        Err(error) if !reads::may_pass(&error) => {
                            this.save_error = Some(error.message.into());
                            cx.notify();
                            true
                        }
                        _ => false,
                    }
                });
                if done.unwrap_or(true) {
                    return;
                }
                let wait = metrics::read_again(tries);
                cx.background_executor().timer(wait).await;
            }
        });
        self.projects.files.entry(project).or_default()._load = Some(load);
    }

    /// The files being added to a project; `None` where Chat keeps none.
    pub fn adding_files(
        &mut self,
        project: &str,
        cx: &mut Context<Self>,
    ) -> Option<Entity<Attachments>> {
        let store = self.files.clone()?;
        let files = self.projects.files.entry(project.to_owned()).or_default();
        if let Some((adding, _)) = &files.adding {
            return Some(adding.clone());
        }
        let adding = Attachments::collecting(store, words(), cx);
        let room = MOST.saturating_sub(files.kept.as_ref().map_or(0, Vec::len));
        adding.update(cx, |adding, _| adding.set_most(room));
        let id = project.to_owned();
        let watch = cx.observe(&adding, move |this, _, cx| {
            this.keep_added(&id, cx);
            cx.notify();
        });
        files.adding = Some((adding.clone(), watch));
        Some(adding)
    }

    /// Keep the files that were read, each under a name of its own.
    fn keep_added(&mut self, project: &str, cx: &mut Context<Self>) {
        let (Some(backend), Some(blobs)) = (self.backend.clone(), self.files.clone()) else {
            return;
        };
        let Some(files) = self.projects.files.get_mut(project) else {
            return;
        };
        // Which names are taken is not known before.
        let (Some(kept), Some((adding, _))) = (&mut files.kept, &files.adding) else {
            return;
        };
        let added = adding.update(cx, |adding, cx| adding.take_each(cx));
        let store = backend.store.projects().files();
        let mut writes = Vec::new();
        for file in added {
            let text = file.text.unwrap_or_default();
            let file = LibraryFile {
                name: free_name(&file.name, kept),
                file: file.blob,
                media_type: file.media_type,
                bytes: file.bytes,
                text_bytes: text.len() as u64,
                cut: Cut::of_text(&text),
            };
            writes.push((file.file.clone(), store.add(project, &file, &text)));
            kept.push(file);
        }
        let room = MOST.saturating_sub(kept.len());
        files.changes += writes.len() as u64;
        adding.update(cx, |adding, _| adding.set_most(room));
        for (blob, write) in writes {
            let blobs = blobs.clone();
            self.write_file(
                async move {
                    let written = write.await;
                    // After any other error it may have been kept.
                    if (written.as_ref()).is_err_and(|error| !reads::may_pass(error)) {
                        let _ = blobs.delete(&blob).await;
                    }
                    written
                },
                cx,
            );
        }
    }

    /// Take a file out of a project. Chats that began with it keep it.
    pub fn remove_project_file(&mut self, project: &str, file: &BlobId, cx: &mut Context<Self>) {
        let (Some(backend), Some(blobs)) = (self.backend.clone(), self.files.clone()) else {
            return;
        };
        let Some(files) = self.projects.files.get_mut(project) else {
            return;
        };
        let kept = files.kept.get_or_insert_default();
        kept.retain(|kept| kept.file != *file);
        files.changes += 1;
        let room = MOST.saturating_sub(kept.len());
        if let Some((adding, _)) = &files.adding {
            adding.update(cx, |adding, _| adding.set_most(room));
        }
        let gone = backend.store.projects().files().remove(project, file);
        let file = file.clone();
        self.write_file(
            async move {
                gone.await?;
                // Nothing names it any more, so a refusal is no loss.
                let _ = blobs.delete(&file).await;
                Ok(())
            },
            cx,
        );
        cx.notify();
    }

    /// Writes happen in the order they were asked for.
    fn write_file(
        &mut self,
        write: impl Future<Output = Result<(), HostError>> + 'static,
        cx: &mut Context<Self>,
    ) {
        let (before, done) = self.next_write();
        self.save(
            async move {
                let _done = done;
                let _ = before.await;
                write.await.map_err(|error| (error.message, Vec::new()))
            },
            cx,
        );
    }

    /// A chat was moved: one whose first message has not gone yet begins
    /// with the files of the project it is in now.
    pub(super) fn files_of_moved(&self, chat: &str, project: Option<&str>, cx: &mut Context<Self>) {
        let Some(thread) = self.threads.get(chat).cloned() else {
            return;
        };
        let Some(prompt) = thread.read(cx).first_unsent() else {
            return;
        };
        thread.update(cx, |thread, _| thread.set_opening(None));
        if let Some(project) = project {
            self.give_project_files(&thread, project, &prompt, chat, cx);
        }
    }

    /// Let a new chat's first message carry what its project keeps.
    pub(in crate::shell) fn give_project_files(
        &self,
        thread: &Entity<ConversationView>,
        project: &str,
        prompt: &Prompt,
        chat: &str,
        cx: &mut Context<Self>,
    ) {
        let (Some(backend), Some(blobs)) = (&self.backend, &self.files) else {
            return;
        };
        let texts = prompt.files.iter().filter_map(|file| file.text.as_ref());
        let taken = prompt.text.len() + texts.map(String::len).sum::<usize>();
        let route = self
            .kept
            .as_ref()
            .and_then(|kept| kept.access.route(chat, self.unnamed.contains(chat)));
        let host = backend.host.clone();
        let budget = HOSTED_OPENING.min(MESSAGE.saturating_sub(taken));
        let name = self.projects.get(project).map(|project| &project.name);
        let name = copy::files_in(name.map_or("", String::as_str));
        let (store, blobs) = (backend.store.projects().files(), blobs.clone());
        let project = project.to_owned();
        let asked = move || {
            let (store, blobs) = (store.clone(), blobs.clone());
            let (project, name) = (project.clone(), name.clone());
            let (route, host) = (route.clone(), host.clone());
            async move {
                let text = match route {
                    Some(route) if route.current(&*host).await => {
                        let room = if route.hosted { budget } else { 0 };
                        opening(&*store, &project, room, READ_PROJECT_FILE).await?
                    }
                    _ => metadata_only(&*store, &project).await?,
                };
                let Some(text) = text else {
                    return Ok(None);
                };
                let (media_type, bytes) = ("text/plain", text.clone().into_bytes());
                let size = bytes.len() as u64;
                Ok(Some(Attachment {
                    blob: blobs.put(media_type, bytes).await?,
                    name,
                    media_type: media_type.to_owned(),
                    bytes: size,
                    text: Some(text),
                }))
            }
            .boxed_local()
        };
        thread.update(cx, |thread, _| thread.set_opening(Some(Rc::new(asked))));
    }

    /// The page's list of files, with a way to add one.
    pub(super) fn files_section(
        &mut self,
        project: &Project,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let adding = self.adding_files(&project.id, cx)?;
        let route = self.project_route().map(|route| route.hosted);
        let hosted = route == Some(true);
        let kept = self.project_files(&project.id);
        let quiet = cx.theme().muted_foreground;
        let goes = going(kept, if hosted { HOSTED_OPENING } else { 0 });
        let row = |(file, goes): (&LibraryFile, bool)| {
            let (id, blob) = (project.id.clone(), file.file.clone());
            let mut facts = vec![copy::size(file.bytes)];
            facts.extend(file.cut.map(|cut| words().cut(cut).to_string()));
            if hosted && !goes {
                facts.push(copy::FILE_LATER.to_owned());
            }
            let remove = Button::new("remove")
                .ghost()
                .xsmall()
                .icon(icons::close())
                .tooltip(copy::remove_file(&file.name))
                .accessibility_label(copy::remove_file(&file.name))
                .on_click(
                    cx.listener(move |shell, _, _, cx| shell.remove_project_file(&id, &blob, cx)),
                );
            let name = SharedString::from(format!("project-file-{}", file.file.as_str()));
            let row = MediaListRow::new("row", file.name.clone())
                .compact()
                .secondary(facts.join(" \u{b7} "))
                .trailing(remove);
            div().id(name).w_full().test_support().child(row)
        };
        let rows: Vec<_> = kept.iter().zip(goes).map(row).collect();
        let states = adding.read(cx).files().into_iter();
        let reading = states.filter(|(.., state)| *state == FileState::Reading);
        let reading: Vec<_> = reading
            .map(|(id, name, _)| {
                let id = SharedString::from(format!("project-file-reading-{id}"));
                let row = MediaListRow::new(id, name).compact();
                row.secondary(copy::FILE_READING)
            })
            .collect();
        let about = match (kept.len(), route) {
            (0, _) => None,
            (_, Some(true)) => Some(copy::FILES_HOSTED),
            (_, Some(false)) => Some(copy::FILES_LOCAL),
            (_, None) => Some(copy::FILES_METADATA),
        };
        let count = copy::files(kept.len());
        let (pick, drop) = (adding.clone(), adding.clone());
        let head = MediaListRow::new("project-files-row", copy::FILES)
            .secondary(count)
            .when(!project.archived, |row| {
                row.trailing(
                    Button::new("project-files-add")
                        .outline()
                        .small()
                        .label(copy::ADD)
                        .on_click(move |_, _, cx| pick.update(cx, |files, cx| files.pick(cx))),
                )
            });
        let section = v_flex()
            .id("project-files")
            .w_full()
            .gap_2()
            .child(head)
            .child(
                v_flex()
                    .id("project-files-list")
                    .w_full()
                    .max_h(metrics::project_files_height())
                    .overflow_y_scroll()
                    .children(rows)
                    .children(reading),
            )
            .child(adding)
            .when_some(about, |this, about| {
                this.child(div().px_2().text_sm().text_color(quiet).child(about))
            })
            .when(!project.archived, |this| {
                this.on_drop(move |paths: &ExternalPaths, _, cx| {
                    let paths = paths.paths().to_vec();
                    drop.update(cx, |files, cx| files.add(paths, cx));
                })
            });
        Some(section.into_any_element())
    }
}

/// Delete a project with its files: their rows go with it, their bytes
/// after it.
pub(super) async fn delete_project(
    store: Rc<dyn Store>,
    blobs: Option<Rc<dyn FileStore>>,
    project: String,
) -> Result<(), HostError> {
    let projects = store.projects();
    let kept = projects.files().files(&project).await?;
    projects.change(&project, ProjectChange::Delete).await?;
    let _ = forget_unsent(&store, blobs.as_ref(), &place(&project)).await;
    if let Some(blobs) = blobs {
        for file in kept {
            let _ = blobs.delete(&file.file).await;
        }
    }
    Ok(())
}
