// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The Artifacts screen: tabs by kind, a search field, New, and a tile for
//! each artifact with how it begins. The trash is the last tab.

use conversation_host::kept::{ArtifactKind, ListedArtifact};
use ui::component::alert::Alert;
use ui::component::button::{Button, ButtonVariants as _};
use ui::component::input::{Input, InputEvent, InputState};
use ui::component::menu::{DropdownMenu as _, PopupMenuItem};
use ui::component::tab::{Tab, TabBar};
use ui::component::{ActiveTheme as _, Icon, Sizable as _, h_flex, v_flex};
use ui::extra::card::{Card, CardHeader};
use ui::prelude::*;
use ui::{AnyElement, Entity, SharedString, Window, div};

use super::ArtifactTab;
use crate::copy::artifacts as copy;
use crate::shell::states;
use crate::{ChatShell, clock, icons, metrics};

/// The tabs, in their order.
const TABS: [(ArtifactTab, &str); 6] = [
    (ArtifactTab::All, copy::ALL),
    (ArtifactTab::Kind(ArtifactKind::Document), copy::DOCUMENTS),
    (ArtifactTab::Kind(ArtifactKind::Page), copy::PAGES),
    (ArtifactTab::Kind(ArtifactKind::Table), copy::TABLES),
    (ArtifactTab::Kind(ArtifactKind::Code), copy::CODE),
    (ArtifactTab::Trash, copy::TRASH),
];

impl ChatShell {
    /// The search field, once Artifacts was drawn.
    pub fn artifacts_search(&self) -> Option<&Entity<InputState>> {
        self.artifacts.search.as_ref()
    }

    /// The artifacts the open tab and the search leave, last changed first.
    pub fn shown_artifacts(&self, cx: &ui::App) -> Vec<&ListedArtifact> {
        let words = self.artifacts.search.as_ref();
        let words = words.map(|field| field.read(cx).value().trim().to_lowercase());
        let words = words.unwrap_or_default();
        let tab = self.artifacts.tab;
        let of_tab = |listed: &&ListedArtifact| match tab {
            ArtifactTab::All => !listed.artifact.trashed,
            ArtifactTab::Kind(kind) => !listed.artifact.trashed && listed.artifact.kind == kind,
            ArtifactTab::Trash => listed.artifact.trashed,
        };
        let all = self.artifacts.all.iter().filter(of_tab);
        all.filter(|listed| listed.artifact.title.to_lowercase().contains(&words))
            .collect()
    }

    fn artifacts_field(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<InputState> {
        if let Some(field) = &self.artifacts.search {
            return field.clone();
        }
        let field = cx.new(|cx| InputState::new(window, cx).placeholder(copy::SEARCH));
        let typed = cx.subscribe(&field, |shell, _, event, cx| {
            if matches!(event, InputEvent::Change) {
                shell.artifacts.tiles = metrics::TILES;
                cx.notify();
            }
        });
        self._subscriptions.push(typed);
        self.artifacts.search = Some(field.clone());
        field
    }

    pub(in crate::shell) fn render_artifacts(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let search = self.artifacts_field(window, cx);
        let screen = v_flex()
            .id("artifacts")
            .w_full()
            .max_w(metrics::artifacts_width())
            .gap_4();
        if self.artifacts.failed {
            let failed = states::failed(
                "artifacts-failed",
                copy::LOAD_FAILED,
                Self::load_artifacts,
                cx,
            );
            return screen.child(failed).into_any_element();
        }
        if self.artifacts.all.is_empty() {
            let known = self.artifacts.loaded || !self.is_live();
            let start = Some((copy::NEW, Self::new_artifact as states::Start));
            let empty = states::fresh("artifact-first", copy::EMPTY_TITLE, copy::EMPTY, start, cx);
            return screen
                .when(known, |this| this.child(empty))
                .into_any_element();
        }
        let tab = self.artifacts.tab;
        let at = TABS.iter().position(|(other, _)| *other == tab);
        let tabs = TabBar::new("artifacts-tabs")
            .pill()
            .selected_index(at.unwrap_or_default())
            .children(TABS.map(|(_, name)| Tab::new().label(name)))
            .on_click(cx.listener(|shell, at: &usize, _, cx| {
                shell.show_artifacts(TABS[*at].0, cx);
            }));
        let field = Input::new(&search)
            .id("artifacts-search-field")
            .aria_label(copy::SEARCH)
            .prefix(Icon::new(icons::search()).small());
        let bar = h_flex()
            .w_full()
            .gap_2()
            .child(div().w(metrics::search_width()).child(field))
            .child(div().flex_1())
            .child(new_button("artifact-new", cx));
        let shown = self.shown_artifacts(cx);
        let searching = !search.read(cx).value().trim().is_empty();
        let empty = match (shown.is_empty(), tab) {
            (false, _) => None,
            (true, _) if searching => Some(states::no_match("artifacts-none", copy::NONE_MATCH)),
            (true, ArtifactTab::Trash) => Some(states::fresh(
                "artifacts-trash-empty",
                copy::TRASH_EMPTY,
                copy::TRASH_EMPTY_BODY,
                None,
                cx,
            )),
            (true, _) => Some(states::fresh(
                "artifacts-none-of-kind",
                copy::NONE_OF_KIND,
                copy::NONE_OF_KIND_BODY,
                None,
                cx,
            )),
        };
        let trashed = !shown.is_empty() && tab == ArtifactTab::Trash;
        let more = shown.len() > self.artifacts.tiles;
        let tiles = shown.iter().take(self.artifacts.tiles);
        let tiles: Vec<_> = tiles.map(|listed| self.tile(listed, cx)).collect();
        // Measure the grid itself: both the rail and the detail pane can
        // change its width without a window resize.
        let columns = self.artifacts.columns.max(1);
        let grid = div()
            .grid()
            .grid_cols(columns)
            .w_full()
            .gap(metrics::artifact_gap())
            .children(tiles);
        let resize = cx.processor(|shell, bounds: Vec<ui::Bounds<ui::Pixels>>, _, cx| {
            if let Some(grid) = bounds.first() {
                let next = metrics::artifact_columns(grid.size.width);
                if next != shell.artifacts.columns {
                    shell.artifacts.columns = next;
                    cx.notify();
                }
            }
        });
        screen
            .child(bar)
            .child(h_flex().w_full().child(tabs))
            .when(trashed, |this| {
                this.child(Alert::info("artifacts-trash-note", copy::TRASH_NOTE))
            })
            .children(empty)
            .child(div().w_full().on_children_prepainted(resize).child(grid))
            .when(more, |this| {
                this.child(
                    h_flex().child(
                        Button::new("artifacts-more")
                            .ghost()
                            .small()
                            .label(crate::copy::archive::SHOW_MORE)
                            .on_click(cx.listener(|shell, _, _, cx| {
                                shell.artifacts.tiles += metrics::TILES;
                                cx.notify();
                            })),
                    ),
                )
            })
            .into_any_element()
    }

    /// One artifact: its name, what it is and when it changed, and how it
    /// begins.
    fn tile(&self, listed: &ListedArtifact, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let artifact = &listed.artifact;
        let id = artifact.id.clone();
        let theme = cx.theme();
        let (quiet, mono) = (theme.muted_foreground, theme.mono_font_family.clone());
        // The token is see-through, and a card's shadow would show behind it.
        let picked = theme.background.blend(theme.muted);
        let about = copy::about(artifact.kind, clock::days_since(listed.changed_at, cx));
        let lines = preview(artifact.kind, &listed.preview);
        let lines = lines.into_iter().map(|line| div().truncate().child(line));
        let begins = div()
            .w_full()
            .h(metrics::tile_preview_height())
            .overflow_hidden()
            .text_xs()
            .text_color(quiet)
            .when(artifact.kind != ArtifactKind::Document, |this| {
                this.font_family(mono)
            })
            .children(lines);
        let open = self.open_artifact_id() == Some(&artifact.id);
        Card::new(SharedString::from(format!("artifact-tile-{id}")))
            .w_full()
            .min_w_0()
            .when(open, |card| card.bg(picked))
            .header(
                CardHeader::new()
                    .icon(Icon::new(icons::artifact(artifact.kind)))
                    .title_element(div().truncate().child(artifact.title.clone()))
                    .description(div().truncate().child(about.clone()))
                    .action(self.artifact_menu(listed, cx)),
            )
            .child(begins)
            .accessibility_label(format!("{}, {about}", artifact.title))
            .on_click(cx.listener(move |shell, _, _, cx| shell.open_artifact(&id, cx)))
    }

    /// A tile's menu: open, its chat, rename, duplicate and to the trash;
    /// in the trash, out of it and gone for good.
    fn artifact_menu(
        &self,
        listed: &ListedArtifact,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let (view, id) = (cx.entity(), listed.artifact.id.clone());
        let trashed = listed.artifact.trashed;
        let has_chat = self.chat_of_artifact(&id).is_some();
        Button::new(SharedString::from(format!("artifact-menu-{id}")))
            .ghost()
            .xsmall()
            .icon(icons::more())
            .tooltip(crate::copy::MORE)
            .accessibility_label(crate::copy::more_for(&listed.artifact.title))
            .dropdown_menu(move |menu, _, _| {
                let item = |name: &'static str, label: &'static str, icon, act: Act| {
                    let (view, id) = (view.clone(), id.clone());
                    PopupMenuItem::new(label)
                        .id(name)
                        .icon(icon)
                        .on_click(move |_, window, cx| {
                            view.update(cx, |shell, cx| act(shell, &id, window, cx))
                        })
                };
                let open = item(
                    "artifact-open",
                    crate::copy::OPEN,
                    icons::open(),
                    |s, id, _, cx| s.open_artifact(id, cx),
                );
                let chat = item(
                    "artifact-chat",
                    copy::OPEN_CHAT,
                    icons::chat(),
                    ChatShell::open_chat_of_artifact,
                );
                let menu = menu
                    .min_w(metrics::menu_width())
                    .item(open)
                    .item(chat.disabled(!has_chat));
                if trashed {
                    let restore = |s: &mut ChatShell,
                                   id: &str,
                                   window: &mut Window,
                                   cx: &mut Context<ChatShell>| {
                        s.trash_artifact(id, false, cx);
                        s.focus_back(window, cx);
                    };
                    let delete = item(
                        "artifact-delete",
                        copy::DELETE,
                        icons::delete(),
                        ChatShell::confirm_delete_artifact,
                    );
                    return menu
                        .item(item(
                            "artifact-restore",
                            copy::RESTORE,
                            icons::restore(),
                            restore,
                        ))
                        .separator()
                        .item(delete.destructive());
                }
                let trash = |s: &mut ChatShell,
                             id: &str,
                             window: &mut Window,
                             cx: &mut Context<ChatShell>| {
                    s.trash_artifact(id, true, cx);
                    s.focus_back(window, cx);
                };
                menu.item(item(
                    "artifact-rename",
                    crate::copy::RENAME,
                    icons::rename(),
                    ChatShell::ask_rename_artifact,
                ))
                .item(item(
                    "artifact-duplicate",
                    copy::DUPLICATE,
                    icons::duplicate(),
                    |s, id, _, cx| s.duplicate_artifact(id, cx),
                ))
                .separator()
                .item(item("artifact-trash", copy::TO_TRASH, icons::delete(), trash).destructive())
            })
    }
}

type Act = fn(&mut ChatShell, &str, &mut Window, &mut Context<ChatShell>);

fn new_button(id: &'static str, cx: &mut Context<ChatShell>) -> Button {
    Button::new(id)
        .primary()
        .icon(icons::add())
        .label(copy::NEW)
        .on_click(cx.listener(|shell, _, window, cx| shell.new_artifact(window, cx)))
}

/// The first lines of a text that have something in them. A document's go
/// without the marks that style them.
fn preview(kind: ArtifactKind, text: &str) -> Vec<String> {
    let lines = text.lines().filter_map(|line| {
        let line = line.trim_end().replace('\t', "  ");
        let line = match kind {
            ArtifactKind::Document => {
                let line = line.trim_start_matches(['#', '>']);
                line.replace("**", "").replace('`', "").trim().to_owned()
            }
            _ => line,
        };
        (!line.trim().is_empty()).then_some(line)
    });
    lines.take(metrics::TILE_LINES).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tile_shows_the_first_lines_that_say_something() {
        let text = "# Launch\n\n> **Two** weeks\n\n- `Book` the hall\n";
        let shown = preview(ArtifactKind::Document, text);
        assert_eq!(shown, ["Launch", "Two weeks", "- Book the hall"]);
        let code = preview(ArtifactKind::Code, "# a note\n\nif x:\n\treturn **y\n");
        assert_eq!(code, ["# a note", "if x:", "  return **y"]);
        let long = "line\n".repeat(40);
        let long = preview(ArtifactKind::Table, &long);
        assert_eq!(long.len(), metrics::TILE_LINES);
    }
}
