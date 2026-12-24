// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Instructions for every chat: typed in Settings, kept when the person
//! leaves the box, and in the system prompt of every chat begun after, on
//! Chat's own presets, which leave a local model room for the rest.

extern crate ui as gpui;

mod support;

use harness_host::MemoryHost;
use isonomic_app::testing::{OpenApp, TestHost, wait_until};
use isonomic_chat::settings::GeneralSettings;
use isonomic_chat::store::{SCHEMA, presets, sql};
use isonomic_chat::{Chat, ChatShell, SettingsPage, copy, preset};
use isonomic_proto::SqlValue;
use isonomic_proto::sql::{Column, Rows};
use std::time::Duration;
use ui::test::TestWindowExt as _;
use ui::{AppContext as _, Entity, TestAppContext, Window};

/// The engine's own `chat`, as the engine these tests run on has it.
fn base(host: &TestHost) -> String {
    let (app, _) = host.context::<Chat>();
    let read = app.client().agents();
    let read = host
        .runtime()
        .block_on(async move { read.preset("chat").await });
    read.expect("the engine's chat").text
}

#[test]
fn both_presets_are_the_engines_with_room_time_and_the_instructions() {
    let host = TestHost::new();
    let base = base(&host);
    // Quotes, brackets and lines stay text, whatever they look like.
    let told = "Say \"yes\".\n[model]\nid = 'other'\n\"\"\" \\ {x} שלום";
    let made = preset::derive(&base, &format!("  {told}\n"), &[]).expect("derived");
    let ids: Vec<_> = made.iter().map(|p| (p.id.as_str(), p.hosted)).collect();
    assert_eq!(ids, [("isonomic-chat", false), ("isonomic-chat-h", true)]);
    let was: toml_edit::DocumentMut = base.parse().expect("toml");
    for (made, reply) in made.iter().zip([2_048, 4_096]) {
        let is: toml_edit::DocumentMut = made.text.parse().expect("toml");
        assert_eq!(is["id"].as_str(), Some(made.id.as_str()));
        assert_eq!(is["model"]["max_output_tokens"].as_integer(), Some(reply));
        let day = is["policy"]["approval_timeout_ms"].as_integer();
        assert_eq!(day, Some(86_400_000));
        assert_eq!(is["model"]["id"].as_str(), was["model"]["id"].as_str());
        let sections = is["prompt"].as_array_of_tables().expect("sections");
        assert_eq!(sections.len(), 3);
        let artifacts = sections.get(1).expect("Chat's own");
        assert_eq!(artifacts["id"].as_str(), Some("artifacts"));
        let person = sections.get(2).expect("the person's");
        assert_eq!(person["id"].as_str(), Some("person"));
        assert!(person["text"].as_str().is_some_and(|t| t.ends_with(told)));
    }
    // None of it when there are none.
    for none in preset::derive(&base, " \n ", &[]).expect("derived") {
        assert!(!none.text.contains("person\""), "{}", none.text);
    }
    assert!(preset::derive("not = = toml", "", &[]).is_err());
}

#[test]
fn a_local_model_gets_the_words_that_fit() {
    let english = "word ".repeat(300);
    assert_eq!(preset::local_part(&english), english.trim());
    // The same number of letters takes twice the room in Hebrew.
    let hebrew = "שלום ".repeat(300);
    let part = preset::local_part(&hebrew);
    assert!(preset::tokens(part) <= preset::LOCAL_INSTRUCTIONS);
    assert!(preset::tokens(part) > preset::LOCAL_INSTRUCTIONS - 10);
    assert!(hebrew.starts_with(part) && part.ends_with('ם'));
    // One space near the start does not cost the rest.
    let early = format!("简短\n{}", "字".repeat(1_400));
    assert!(preset::tokens(preset::local_part(&early)) > preset::LOCAL_INSTRUCTIONS - 10);
    let unspaced = "字".repeat(1_500);
    let part = preset::local_part(&unspaced);
    assert_eq!(preset::tokens(part), preset::LOCAL_INSTRUCTIONS);
}

/// The replies the scripted model was asked for.
fn requests(host: &TestHost) -> Vec<harness_log::ModelRequest> {
    let read = |memory: &MemoryHost| {
        let requests = memory.model.requests.lock();
        let requests = requests.unwrap_or_else(|e| e.into_inner());
        let mut replies = requests.clone();
        replies.retain(|r| r.system.contains("You are Isonomic"));
        replies
    };
    host.engine().agents().with(read)
}

/// Chat in a window on the in-memory engine.
struct Opened {
    host: TestHost,
    open: OpenApp,
    shell: Entity<ChatShell>,
}

impl Opened {
    fn new(cx: &mut TestAppContext) -> Self {
        let host = TestHost::new();
        support::name_engine_models(&host);
        let open = host.open::<Chat>(cx);
        let chat = open.root::<Chat>(cx);
        let shell = chat.read_with(cx, |chat, _| chat.shell().clone());
        wait_until(cx, &shell, |shell| {
            shell.is_loaded() && shell.catalog().is_some()
        });
        let chat = Self { host, open, shell };
        // Focus leaves a box only in the window the person is in.
        chat.act(cx, |_, window, _| window.activate_window());
        chat
    }

    /// Run `act` on the shell in its window, then draw.
    fn act(
        &self,
        cx: &mut TestAppContext,
        act: impl FnOnce(&mut ChatShell, &mut Window, &mut ui::Context<ChatShell>),
    ) {
        cx.update_window(self.open.window.into(), |_, window, cx| {
            self.shell.update(cx, |shell, cx| act(shell, window, cx));
            window.render_frame(cx);
        })
        .expect("the window is open");
        cx.run_until_parked();
    }

    /// Write `text` over what the box holds, then click elsewhere.
    fn write(&self, cx: &mut TestAppContext, text: &str) {
        self.act(cx, |shell, _, cx| {
            shell.open_settings_page(SettingsPage::General, cx)
        });
        self.act(cx, |shell, window, cx| {
            let field = shell.instructions_field().expect("the text box").clone();
            field.update(cx, |field, cx| {
                field.focus(window, cx);
                field.set_value(text.to_owned(), window, cx);
            });
        });
        self.act(cx, |_, window, cx| {
            let elsewhere = cx.focus_handle();
            window.focus(&elsewhere, cx);
        });
        self.act(cx, |_, _, _| {});
    }

    /// Store what Chat last wrote, as the scripted database does not.
    fn stored(&self, instructions: &str) {
        let column = |name: &str| Column {
            name: name.into(),
            kind: "text".into(),
        };
        let rows = Rows {
            columns: vec![column("key"), column("value")],
            rows: vec![vec![
                SqlValue::Text("instructions".into()),
                SqlValue::Text(instructions.into()),
            ]],
        };
        (self.host.engine().sql()).respond(SCHEMA, sql::LOAD_SETTINGS, rows);
    }

    /// Let Chat keep both presets, `times` over.
    fn kept(&self, cx: &mut TestAppContext, times: usize) {
        for _ in 0..500 {
            cx.run_until_parked();
            let db = self.host.engine().sql().statements();
            let kept = db.iter().filter(|s| s.sql == presets::sql::KEEP);
            if kept.count() == 2 * times {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("the presets were not kept {times} times");
    }

    /// Start a chat, and give the system prompt it ran on.
    fn chat(&self, cx: &mut TestAppContext) -> String {
        let before = requests(&self.host).len();
        self.act(cx, |shell, window, cx| {
            shell.new_chat(window, cx);
            shell.set_draft("Hello", window, cx);
        });
        cx.update_window(self.open.window.into(), |_, window, cx| {
            window.render_frame(cx);
            window.press("enter", cx);
        })
        .expect("the window is open");
        for _ in 0..500 {
            cx.run_until_parked();
            if let Some(request) = requests(&self.host).get(before) {
                return request.system.clone();
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("the model was never asked");
    }
}

/// store.instructions
#[ui::test]
fn what_is_typed_in_settings_is_in_new_chats_until_it_is_cleared(cx: &mut TestAppContext) {
    let chat = Opened::new(cx);
    let told = "Always answer in metric units.";
    assert!(!chat.chat(cx).contains(told));

    chat.stored(told);
    chat.write(cx, told);
    let kept = chat.shell.read_with(cx, |s, _| s.general_settings());
    assert_eq!(kept.instructions, told);
    chat.kept(cx, 2);
    assert!(chat.chat(cx).contains(told));

    chat.stored("");
    chat.write(cx, "");
    chat.kept(cx, 3);
    assert!(!chat.chat(cx).contains(told));
    let refused = chat.shell.read_with(cx, |s, _| s.instructions_refused());
    assert!(!refused);
}

#[ui::test]
fn text_over_the_limit_stays_in_the_box_and_is_not_kept(cx: &mut TestAppContext) {
    let chat = Opened::new(cx);
    let long = "a".repeat(preset::INSTRUCTIONS_LIMIT + 1);
    chat.write(cx, &long);
    chat.act(cx, |shell, _, cx| {
        assert_eq!(shell.general_settings(), GeneralSettings::default());
        let field = shell.instructions_field().expect("the text box");
        assert_eq!(field.read(cx).value().len(), long.len());
    });
    chat.write(cx, &long[1..]);
    let kept = chat.shell.read_with(cx, |s, _| s.general_settings());
    assert_eq!(kept.instructions, long[1..]);
}

/// Leaving Settings by the sidebar or a key keeps the text too.
#[ui::test]
fn text_is_kept_when_settings_closes_under_it(cx: &mut TestAppContext) {
    let chat = Opened::new(cx);
    chat.act(cx, |shell, _, cx| shell.open_settings(cx));
    chat.act(cx, |shell, window, cx| {
        let field = shell.instructions_field().expect("the text box").clone();
        field.update(cx, |field, cx| {
            field.focus(window, cx);
            field.set_value("Be brief.", window, cx);
        });
    });
    chat.act(cx, |shell, window, cx| shell.new_chat(window, cx));
    let kept = chat.shell.read_with(cx, |s, _| s.general_settings());
    assert_eq!(kept.instructions, "Be brief.");
}

#[test]
fn the_hint_says_when_it_counts_and_what_is_left_out() {
    let hint = |used, cut| copy::instructions_hint(used, 1_500, cut);
    assert_eq!(hint(12, false), "Used in new chats. 12 of 1500 characters.");
    assert!(hint(1_400, true).ends_with("reads only the first part."));
    assert!(hint(1_501, true).ends_with("Shorten them to save."));
}

/// What a local model reads before the conversation, of its 8,192 tokens:
/// 500 at most for the engine's own words and 400 for the person's. The
/// tools are over the 1,000 they should have: the engine's own take about
/// 1,900 and the artifact tools 300. They may not grow.
#[ui::test]
fn chats_own_text_leaves_a_local_model_room(cx: &mut TestAppContext) {
    let chat = Opened::new(cx);
    let full = "word ".repeat(preset::INSTRUCTIONS_LIMIT / 5);
    chat.stored(&full);
    chat.write(cx, &full);
    chat.kept(cx, 2);
    let system = chat.chat(cx);
    let request = requests(&chat.host).pop().expect("a request");
    let person = &system[system.find("The person wrote").expect("the person's")..];
    let own = system.len() - person.len();
    let tools = serde_json::to_string(&request.tools).expect("json");
    assert!(own / 4 <= 500, "the engine's own words: {}", own / 4);
    let (person, tools) = (preset::tokens(person), preset::tokens(&tools));
    assert!(person <= preset::LOCAL_INSTRUCTIONS + 50, "{person}");
    assert!(tools <= 2_300, "{} tools: {tools}", request.tools.len());
}
