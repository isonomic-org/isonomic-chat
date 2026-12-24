// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The live screenshot states: what each one sends, streams and stops.

pub(crate) mod search;

use conversation_host::{ScriptedHost, ScriptedReply, ScriptedTool};
use conversation_model::schema::Value;
use conversation_model::{Availability, ModelCatalog, ModelOption};
use isonomic_chat::{Route, SettingsPage};
use ui::test::TestWindowExt as _;

use crate::scene::Scene;

const ANSWER: &str = "Public-key cryptography uses **two keys**: one you share and one you keep.\n\n1. Anyone can lock a message with your public key.\n2. Only your private key unlocks it.\n\nThat is how a browser and a server agree on a secret without ever sending it.";

/// A call's input through a connection, as a connected-app tool sends it.
fn through(connection: &str, operation: &str, field: &str, value: &str) -> Value {
    Value::object([
        ("connection", Value::from(connection)),
        ("operation", Value::from(operation)),
        ("input", Value::object([(field, Value::from(value))])),
    ])
}

/// A reply that read through a connection first: the call's row, folded.
pub(crate) fn tools(scene: &mut Scene) {
    let read = ScriptedTool::new(
        "connection_call",
        through("Design files", "list_files", "folder", "Q4 launch"),
        "plan.md, budget.xlsx, notes.md",
    );
    scene.host().script(
        ScriptedReply::text(
            "The Q4 launch folder has three files: the plan, the budget and your notes.",
        )
        .with_tool(read)
        .with_title("Q4 launch files"),
    );
    scene.send("What is in my Q4 launch folder?");
    scene.host().finish();
    scene.settle();
}

/// A call that changes something, waiting for the person: its row and the
/// approval card, with the status bar's Stop.
pub(crate) fn approval(scene: &mut Scene) {
    let act = ScriptedTool::new(
        "connection_call",
        through(
            "Tasks",
            "create_task",
            "title",
            "Book the room for Thursday",
        ),
        "Created.",
    )
    .asking("connection_call create_task");
    scene.host().script(
        ScriptedReply::text("Added the task.")
            .with_tool(act)
            .with_title("Book the room"),
    );
    scene.send("Add a task to book the room for Thursday.");
    scene.host().finish();
    scene.settle();
}

/// A finished exchange, a second reply stopped part way (continue shows),
/// and the quiet divider of a compaction between them.
pub(crate) fn thread(scene: &mut Scene) {
    scene
        .host()
        .script(ScriptedReply::text(ANSWER).with_title("Public-key cryptography"));
    scene.host().script(ScriptedReply::text("A digital signature is the reverse: you lock with your private key, and anyone can check it with your public key."));
    scene.send("Explain how public-key cryptography works, in plain terms.");
    scene.host().finish();
    scene.settle();
    let session = scene.host().sessions()[0].clone();
    scene
        .host()
        .compact(&session, "Earlier messages are not shown to the model.");
    scene.reply("And signatures?");
    scene.host().pump(9);
    scene.settle();
    scene.shell(|shell, _, cx| {
        if let Route::Session(id) = shell.route().clone()
            && let Some(thread) = shell.thread(&id).cloned()
        {
            thread.update(cx, |thread, cx| thread.stop(cx));
        }
    });
    scene.settle();
}

/// A reply part way through streaming, with reasoning done.
pub(crate) fn streaming(scene: &mut Scene) {
    scene
        .host()
        .script(ScriptedReply::text(ANSWER).with_reasoning("Plain terms, one analogy, short."));
    scene.send("Explain how public-key cryptography works, in plain terms.");
    scene.host().pump(20);
    scene.settle();
}

/// A reply written twice: the second shows, with the pager.
pub(crate) fn versions(scene: &mut Scene) {
    scene.host().script(
        ScriptedReply::text("Try a short walk after lunch.").with_title("Afternoon energy"),
    );
    scene.send("One tip for afternoon energy?");
    scene.host().finish();
    scene.settle();
    scene.host().script(ScriptedReply::text(
        "Drink a glass of water before you reach for coffee.",
    ));
    scene.again(0);
    scene.host().finish();
    scene.settle();
}

/// A sent prompt open for editing, its reply below.
pub(crate) fn editing(scene: &mut Scene) {
    scene.host().script(
        ScriptedReply::text("Try a short walk after lunch.").with_title("Afternoon energy"),
    );
    scene.send("One tip for afternoon energy?");
    scene.host().finish();
    scene.settle();
    scene.begin_edit(0);
}

/// A failed send with try again, and a conversation too large.
pub(crate) fn errors(scene: &mut Scene) {
    scene.host().script(ScriptedReply::text("Sure."));
    scene.host().script(ScriptedReply::too_large(
        "This conversation is too long for the model. Start a new chat to keep going.",
    ));
    scene.send("Hello");
    scene.host().finish();
    scene.settle();
    scene.reply("One more question");
    scene.settle();
}

/// Thinking before any words of the reply.
pub(crate) fn thinking(scene: &mut Scene) {
    scene.host().script(
        ScriptedReply::text("Here is a plan.").with_reasoning("Picking an analogy that holds up"),
    );
    scene.send("Explain public-key cryptography with one analogy.");
    scene.host().pump(5);
    scene.settle();
}

/// A reply with a heading, a list and a code block.
pub(crate) fn markdown(scene: &mut Scene) {
    scene.host().script(
        ScriptedReply::text(
            "Signing takes three steps.\n\n## The two jobs it does\n\n- Encryption: anyone can lock a message with your public key.\n- Signatures: you sign with your private key.\n\n```rust\nfn sign(message: &[u8], key: &PrivateKey) -> Signature {\n    key.sign(message)\n}\n```",
        )
        .with_title("Signing"),
    );
    scene.send("How do I sign a message?");
    scene.host().finish();
    scene.settle();
}

/// A send the host refused: the bar says so and offers Try again.
pub(crate) fn failed(scene: &mut Scene) {
    scene
        .host()
        .script(ScriptedReply::text("Sure.").with_title("Hello"));
    scene.send("Hello");
    scene.host().finish();
    scene.settle();
    // Nothing is scripted, so the host refuses this one.
    scene.reply("One more question");
    scene.settle();
}

/// Two installed models and one to download; the recommended one first.
pub(crate) fn models(host: &ScriptedHost) {
    let option = |id: &str, name: &str, availability| ModelOption {
        id: id.into(),
        name: name.into(),
        remote: id.contains('/'),
        availability,
    };
    host.set_models(ModelCatalog::new(
        vec![
            option("small", "Small", Availability::Installed),
            option("medium", "Medium", Availability::Installed),
            option("large", "Large", Availability::NotInstalled),
            option("acme/huge", "Huge", Availability::Installed),
        ],
        Some("medium".into()),
    ));
}

/// No chat model installed: home asks to install the recommended one.
pub(crate) fn install(host: &ScriptedHost) {
    let option = |id: &str, name: &str| ModelOption {
        id: id.into(),
        name: name.into(),
        remote: false,
        availability: Availability::NotInstalled,
    };
    host.set_models(ModelCatalog::new(
        vec![option("small", "Small"), option("medium", "Medium")],
        Some("medium".into()),
    ));
}

/// A long reply streamed a word at a time and finished, then a second
/// prompt stopped at its first piece, an opening `**`: the earlier reply
/// stays whole and no raw markup shows.
pub(crate) fn earlier_reply(scene: &mut Scene) {
    scene
        .host()
        .script(ScriptedReply::text(ITINERARY).with_title("A day in Lisbon"));
    scene
        .host()
        .script(ScriptedReply::text("** Morning in Belem."));
    scene.send("Plan one day in Lisbon");
    while scene.host().pump(1) {
        scene.settle();
        scene.frame();
    }
    scene.settle();
    scene.reply("Plan one day in Lisbon");
    scene.host().pump(1);
    scene.settle();
    scene.shell(|shell, _, cx| {
        if let Route::Session(id) = shell.route().clone()
            && let Some(thread) = shell.thread(&id).cloned()
        {
            thread.update(cx, |thread, cx| thread.stop(cx));
        }
    });
    scene.settle();
}

const ITINERARY: &str = "Here is a one-day itinerary for Lisbon:\n\n\
    1. **Morning:** coffee and a pastry in Belem, then the monastery.\n\
    2. **Afternoon:** the tram up to Alfama and the castle walls.\n\
    3. **Evening:** dinner in Bairro Alto and the view from a miradouro.";

/// Settings, Chats: Delete all chats.
pub(crate) fn settings_chats(scene: &mut Scene) {
    scene.shell(|shell, _, cx| shell.open_settings_page(SettingsPage::Chats, cx));
    scene.settle();
}

/// Settings, Chats: the dialog that asks before every chat is deleted.
pub(crate) fn delete_all_confirm(scene: &mut Scene) {
    settings_chats(scene);
    scene.shell(|shell, window, cx| shell.confirm_delete_all(window, cx));
    scene.settle();
}

/// Settings, Inference: a compatible endpoint being added, its connection
/// tested.
pub(crate) fn inference_form(scene: &mut Scene) {
    use conversation_host::inference::{API_KEY, BASE_URL, EndpointKind};
    scene.shell(|shell, window, cx| {
        shell.open_settings_page(isonomic_chat::SettingsPage::Inference, cx);
        let inference = shell.inference().expect("demo mode").clone();
        inference.update(cx, |view, cx| {
            view.add(EndpointKind::Compatible, window, cx);
            view.fill(conversation_ui::NAME_FIELD, "Team server", window, cx);
            view.fill(BASE_URL, "https://models.example.net/v1", window, cx);
            view.fill(API_KEY, "example-key", window, cx);
            view.fill(
                conversation_ui::MODELS_FIELD,
                "general-70b, coder-32b",
                window,
                cx,
            );
            view.test_connection(window, cx);
        });
    });
    scene.settle();
}

/// Settings, Inference: a platform's credentials, saved with fields left
/// empty.
pub(crate) fn inference_platform(scene: &mut Scene) {
    use conversation_host::inference::EndpointKind;
    scene.shell(|shell, window, cx| {
        shell.open_settings_page(isonomic_chat::SettingsPage::Inference, cx);
        let inference = shell.inference().expect("demo mode").clone();
        inference.update(cx, |view, cx| {
            view.add(EndpointKind::Platform("keys".into()), window, cx);
            view.fill(conversation_ui::NAME_FIELD, "Production", window, cx);
            view.fill("region", "eu-central-1", window, cx);
            view.save(window, cx);
        });
    });
    scene.settle();
}

/// Projects: a worker's transcript, opened from its tile on the demo's
/// own transcript host.
pub(crate) fn transcript(scene: &mut Scene) {
    scene.shell(|shell, _, cx| {
        shell.open_projects(cx);
        shell
            .workers()
            .expect("demo mode")
            .clone()
            .update(cx, |view, cx| view.open("w1", cx));
    });
    scene.settle();
}

/// Projects: the transcript of a worker that waits on the person, its
/// question on the card, ready to be answered.
pub(crate) fn worker_question(scene: &mut Scene) {
    scene.shell(|shell, _, cx| {
        shell.open_projects(cx);
        shell
            .workers()
            .expect("demo mode")
            .clone()
            .update(cx, |view, cx| view.open("w2", cx));
    });
    scene.settle();
}

/// Projects: the engine project's coordinator thread, written in: the
/// person's note and the coordinator's answer below its plan.
pub(crate) fn coordinator_thread(scene: &mut Scene) {
    scene.shell(|shell, _, cx| {
        shell.open_projects(cx);
        shell
            .workers()
            .expect("demo mode")
            .clone()
            .update(cx, |view, cx| view.open_thread("engine", cx));
    });
    scene.settle();
    scene.shell(|shell, _, cx| {
        let thread = shell.coordinator_thread().expect("opened").clone();
        thread.update(cx, |view, cx| {
            view.send("Hold the harness pin until Monday.".into(), cx)
        });
    });
    scene.settle();
}

/// Projects: a new worker's form, filled in, in the engine workspace.
pub(crate) fn new_worker(scene: &mut Scene) {
    scene.shell(|shell, _, cx| shell.open_projects(cx));
    scene.settle();
    scene.shell(|shell, window, cx| {
        let workers = shell.workers().expect("demo mode").clone();
        workers.update(cx, |view, cx| {
            view.new_worker("engine", window, cx);
            view.set_repository("engine", true, cx);
            view.set_repository("sdk", true, cx);
            view.set_after("w3", true, cx);
            view.pick_placement(conversation_host::workers::Placement::Remote, cx);
            view.fill_brief(
                "Document the coordinator calls\nList each call, its fields and its refusals.",
                window,
                cx,
            );
        });
    });
    scene.settle();
}

/// Settings on a backend that offers no inference settings yet.
pub(crate) fn settings_not_offered(scene: &mut Scene) {
    scene
        .shell(|shell, _, cx| shell.open_settings_page(isonomic_chat::SettingsPage::Inference, cx));
    scene.settle();
}

/// Settings, General, on a backend with models: a default model picked,
/// reasoning open, concise replies and the location shared.
pub(crate) fn general_settings(scene: &mut Scene) {
    use isonomic_chat::settings::GeneralSettings;
    scene.shell(|shell, _, cx| {
        shell.set_general_settings(
            GeneralSettings {
                default_model: Some("medium".into()),
                reasoning: conversation_ui::ReasoningDisplay::Expanded,
                share_location: true,
                instructions: "Keep answers short. Use metric units.".into(),
            },
            cx,
        );
        shell.open_settings_page(isonomic_chat::SettingsPage::General, cx);
    });
    scene.settle();
}

/// A document the reply made, open beside the conversation.
pub(crate) fn artifact(scene: &mut Scene) {
    let text = "# Launch plan\n\nTwo weeks, three people.\n\n- Book the hall\n- Send the invitations\n- Pay the caterer\n";
    made(scene, "document", "Launch plan", text);
}

/// The same, in the editor, with a line of the person's. The editor has
/// Tab for itself, so the keyboard is on Done.
pub(crate) fn artifact_editing(scene: &mut Scene) {
    artifact(scene);
    edit_artifact(scene, "Ours: ");
    leave_editor(scene);
}

fn leave_editor(scene: &mut Scene) {
    let mac = cfg!(target_os = "macos");
    scene.press(if mac { "cmd-s" } else { "ctrl-s" });
}

/// The same, and the model wrote before that line was kept.
pub(crate) fn artifact_changed(scene: &mut Scene) {
    artifact(scene);
    edit_artifact(scene, "Ours: ");
    let id = scene.cx.update(|cx| {
        let shell = scene.shell.read(cx);
        let session = shell.sessions()[0].id.clone();
        let view = shell.thread(&session).expect("a chat").read(cx);
        let thread = view.thread();
        let turn = thread.turns().last().expect("a turn");
        let made = conversation_host::kept::Made::read(&turn.tools[0]);
        made.expect("made").id
    });
    let fields = [("id", id), ("append", "- Invite the press\n".to_owned())];
    let input = Value::object(fields.map(|(name, value)| (name, Value::from(value))));
    let change = ScriptedTool::ask_tool("change_artifact", input);
    scene
        .host()
        .script(ScriptedReply::text("Added.").with_tool(change));
    let Route::Session(id) = scene.cx.update(|cx| scene.shell.read(cx).route().clone()) else {
        return;
    };
    scene.shell(|shell, _, cx| {
        let view = shell.thread(&id).expect("a chat").clone();
        view.update(cx, |view, cx| view.send("Add the press".into(), cx));
    });
    for _ in 0..3 {
        scene.settle();
        scene.host().finish();
    }
    scene.settle();
    leave_editor(scene);
}

/// Change by hand what is open beside the conversation.
pub(crate) fn edit_artifact(scene: &mut Scene, words: &str) {
    scene.settle();
    scene.frame();
    scene.frame();
    let click = |_, window: &mut ui::Window, cx: &mut ui::App| window.click("artifact-edit", cx);
    scene.cx.update_window(scene.handle, click).unwrap();
    scene.settle();
    scene.type_in(words);
    scene.settle();
}

/// What several chats made, all in one place.
pub(crate) fn artifacts(scene: &mut Scene) {
    let checklist = "# Launch checklist\n\nTwo weeks, three people.\n\n- Book the hall\n- Send the invitations\n- Pay the caterer\n- Print the programme\n";
    let page = "<!doctype html>\n<html>\n  <head>\n    <title>Acme</title>\n  </head>\n  <body>\n    <h1>Acme launch</h1>\n";
    let script = "import csv\nimport sys\n\nrows = []\nfor name in sys.argv[1:]:\n    with open(name) as file:\n        rows += csv.reader(file)\n";
    let budget =
        "Item,Cost,Paid by\nHall hire,300,Acme\nCatering,1200,Acme\nPrinting,85,Alex Morgan\n";
    for (kind, title, text) in [
        ("document", "Launch checklist", checklist),
        ("page", "Landing page draft", page),
        ("code", "CSV merge script", script),
        ("table", "Budget table", budget),
    ] {
        scene.shell(|shell, window, cx| shell.new_chat(window, cx));
        made(scene, kind, title, text);
    }
    scene.shell(|shell, _, cx| {
        shell.set_second_pane_open(false, cx);
        shell.open_artifacts(cx);
    });
    scene.settle();
}

/// One of them open beside the others.
pub(crate) fn artifacts_open(scene: &mut Scene) {
    artifacts(scene);
    scene.shell(|shell, _, cx| {
        let all = shell.all_artifacts().iter();
        let of = |title: &str| all.clone().find(|l| l.artifact.title == title);
        let id = of("Launch checklist").expect("made").artifact.id.clone();
        shell.open_artifact(&id, cx);
    });
    scene.settle();
}

/// The trash, with one in it.
pub(crate) fn artifacts_trash(scene: &mut Scene) {
    artifacts(scene);
    scene.shell(|shell, _, cx| {
        let id = shell.all_artifacts()[0].artifact.id.clone();
        shell.trash_artifact(&id, true, cx);
        shell.show_artifacts(isonomic_chat::ArtifactTab::Trash, cx);
    });
    scene.settle();
}

/// What a reply made, of one kind, open beside the conversation.
pub(crate) fn made(scene: &mut Scene, kind: &str, title: &str, text: &str) {
    let make = ScriptedTool::ask_tool(
        "make_artifact",
        Value::object([
            ("kind", Value::from(kind)),
            ("title", Value::from(title)),
            ("content", Value::from(text)),
        ]),
    );
    scene
        .host()
        .script(ScriptedReply::text("The plan is in the panel.").with_tool(make));
    scene.send("Write a plan for the launch");
    for _ in 0..3 {
        scene.host().finish();
        scene.settle();
    }
    scene.open_detail();
}

/// The model picker, open over a hosted model that was picked.
pub(crate) fn picker(scene: &mut Scene) {
    scene.shell(|shell, _, cx| shell.pick_model("acme/huge".into(), cx));
    let click = |window: &mut ui::Window, cx: &mut ui::App| {
        window.render_frame(cx);
        window.click((ui::ElementId::from("model-picker"), "trigger"), cx);
    };
    let update = scene
        .cx
        .update_window(scene.handle, |_, w, cx| click(w, cx));
    update.expect("the window is open");
    scene.settle();
}
