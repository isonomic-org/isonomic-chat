// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Chat in the real desktop app, over its real engine and one small model,
//! worked only through what the window shows: ids, names and drawn words. The
//! same steps run headless in `crates/chat/tests/flow.rs`.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use app_driver::{App, Home};
use serde_json::{Value, json};

pub type Outcome<T = ()> = Result<T, String>;

/// How long the window may take to show what a press leads to.
pub const SOON: Duration = Duration::from_secs(60);
/// How long a small model may take over a reply on a machine without a
/// graphics processor, loading it included.
pub const REPLY: Duration = Duration::from_secs(420);
const PRESS_AGAIN: Duration = Duration::from_secs(5);
const LOOK_AGAIN: Duration = Duration::from_millis(200);

/// The message box, by what it is and is called.
fn message_box() -> Value {
    json!({"role": "MultilineTextInput", "name": "Message"})
}

/// A computer with the app on it, set up, with one small model installed.
pub struct Computer {
    program: PathBuf,
    home: Home,
    /// Where what tells why a run failed is left.
    left: PathBuf,
}

impl Computer {
    /// `name` is the run's, for what it leaves behind. The check build is
    /// `ISONOMIC_APP`, and the model's file `ISONOMIC_APP_MODEL`.
    pub fn new(name: &str) -> Outcome<Self> {
        let path = |name: &str| {
            let value = std::env::var(name).map_err(|_| format!("{name} is not set"))?;
            Ok::<_, String>(PathBuf::from(value))
        };
        let (program, model) = (path("ISONOMIC_APP")?, path("ISONOMIC_APP_MODEL")?);
        let home = Home::new().map_err(|e| e.to_string())?;
        let models = home.capsule().join("models");
        std::fs::create_dir_all(&models).map_err(|e| e.to_string())?;
        let file = model.file_name().ok_or("the model's path names no file")?;
        std::fs::copy(&model, models.join(file)).map_err(|e| e.to_string())?;
        let left = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/in-app");
        Ok(Self {
            program,
            home,
            left: left.join(name),
        })
    }

    /// Start the app and open Chat in it, ready to be asked.
    pub fn chat(&self) -> Outcome<Chat> {
        let app = App::start(&self.program, &self.home)?;
        let mut chat = Chat { app };
        println!("the app after {:.1} s", chat.app.started_in.as_secs_f64());
        // A hosted machine's screen is small: the window would open cut off.
        chat.call(json!({"call": "window", "size": [1280, 800]}))?;
        self.within(&mut chat, |chat| {
            chat.shows(json!("rail-com.isonomic.chat"), SOON)?;
            // A press while the window still settles may not be taken: a
            // person presses again.
            let (mut presses, mut last) = (0, None::<Instant>);
            until("Chat's message box", SOON, || {
                if last.is_none_or(|at| at.elapsed() > PRESS_AGAIN) {
                    chat.click(json!("rail-com.isonomic.chat"))?;
                    (presses, last) = (presses + 1, Some(Instant::now()));
                }
                chat.has(message_box())
            })?;
            if presses > 1 {
                println!("Chat opened only at press {presses}");
            }
            // No model, no sending.
            chat.shows(json!("model-picker-trigger"), SOON)
        })?;
        Ok(chat)
    }

    /// Whether an engine runs for this computer's Capsule. One that was
    /// killed holds its lock no longer.
    fn engine_runs(&self) -> bool {
        let lock = self.home.capsule().join("run/engine.lock");
        std::fs::File::open(lock).is_ok_and(|lock| lock.try_lock().is_err())
    }

    /// How many engines have ended in order on this Capsule.
    fn engines_ended(&self) -> usize {
        let log = self.home.capsule().join("logs/engine.log");
        let log = std::fs::read_to_string(log).unwrap_or_default();
        log.lines().filter(|line| *line == "stopped").count()
    }

    /// Quit the app, and wait until its engine has ended too, so that what
    /// is found at the next start was on the disk.
    ///
    /// Known fault of the app's: while it quits it can start another engine,
    /// which is left running. It holds nothing but what it read from the
    /// disk, so the run goes on and says so.
    pub fn quit(&self, chat: Chat) -> Outcome {
        let ended = self.engines_ended();
        let asked = Instant::now();
        chat.quit()?;
        // Each part of an engine's stop has a limit of its own, 135 s in all.
        until("the engine's end", SOON * 3, || {
            Ok(self.engines_ended() > ended)
        })?;
        println!("the engine ended in {:.1} s", asked.elapsed().as_secs_f64());
        if until("no engine", SOON / 6, || Ok(!self.engine_runs())).is_err() {
            println!("KNOWN FAULT: the app started another engine as it quit, and left it running");
        }
        Ok(())
    }

    /// Play `steps`, and keep what tells why when they fail.
    pub fn play(&self, steps: impl FnOnce(&Self) -> Outcome) {
        if let Err(why) = steps(self) {
            if let Err(e) = self.home.keep_logs(&self.left) {
                println!("its logs could not be kept: {e}");
            }
            // The run's log is read first, and these say most. It is a
            // scratch Capsule: nobody's words are in them but the run's.
            let engine = self.home.capsule().join("logs/engine.log");
            for file in [self.home.output(), engine] {
                println!("the end of {}:\n{}", file.display(), last_lines(&file));
            }
            // The services' own, by name, for how busy each was.
            let logs = std::fs::read_dir(self.home.capsule().join("logs"));
            for log in logs.into_iter().flatten().flatten() {
                let size = log.metadata().map(|m| m.len()).unwrap_or_default();
                println!("{}: {size} bytes", log.file_name().display());
            }
            panic!("{why}\nWhat it left is in {}", self.left.display());
        }
    }

    /// Keep a picture of the window and its element tree beside the logs.
    fn keep_window(&self, chat: &mut Chat) {
        let _ = std::fs::create_dir_all(&self.left);
        println!("in front: {}", in_front());
        let picture = self.left.join("window.png");
        if let Err(e) = chat.call(json!({"call": "shot", "path": picture})) {
            println!("no picture of the window: {e}");
        }
        match chat.tree() {
            Ok(tree) => {
                // In the run's log as well, where it is read first.
                let texts = tree["texts"].as_array().into_iter().flatten();
                let words: Vec<_> = texts.filter_map(|text| text["text"].as_str()).collect();
                println!("the window read: {}", words.join(" | "));
                let mut named = Vec::new();
                every(&tree["nodes"], &mut |node| {
                    if let (Some(name), true) =
                        (node["name"].as_str(), node["state"]["visible"] == true)
                    {
                        named.push(format!("{} {name:?}", node["role"].as_str().unwrap_or("?")));
                    }
                });
                println!("and showed: {}", named.join(", "));
                let _ = std::fs::write(self.left.join("tree.json"), format!("{tree:#}"));
            }
            Err(e) => println!("no tree of the window: {e}"),
        }
    }

    /// Do `steps` in the window, and keep how it looked when they fail.
    pub fn within<T>(
        &self,
        chat: &mut Chat,
        steps: impl FnOnce(&mut Chat) -> Outcome<T>,
    ) -> Outcome<T> {
        steps(chat).inspect_err(|_| self.keep_window(chat))
    }
}

/// Chat, open in the running app.
pub struct Chat {
    app: App,
}

impl Chat {
    fn call(&mut self, request: Value) -> Outcome<Value> {
        self.app
            .call(&request)
            .map_err(|why| format!("{request}: {why}"))
    }

    fn click(&mut self, target: Value) -> Outcome {
        self.call(json!({"call": "act", "action": "click", "target": target}))
            .map(drop)
    }

    fn tree(&mut self) -> Outcome<Value> {
        self.call(json!({"call": "tree", "texts": true}))
    }

    /// Whether anything on show is `target`.
    pub fn has(&mut self, target: Value) -> Outcome<bool> {
        let found = self.call(json!({"call": "find", "target": target}))?;
        Ok(first(&found, &|node| {
            node["visible"] == true || node["state"]["visible"] == true
        })
        .is_some())
    }

    pub fn shows(&mut self, target: Value, limit: Duration) -> Outcome {
        until(&target.to_string(), limit, || self.has(target.clone()))
    }

    /// What is written in the message box.
    fn written(&mut self) -> Outcome<String> {
        let found = self.call(json!({"call": "find", "target": message_box()}))?;
        let node = first(&found, &|node| node.get("value").is_some());
        Ok(node
            .and_then(|node| node["value"].as_str())
            .unwrap_or_default()
            .to_owned())
    }

    /// Type into the message box, and check that the words are in it.
    pub fn write(&mut self, words: &str) -> Outcome {
        self.click(message_box())?;
        self.call(json!({"call": "type", "text": words}))?;
        let written = self.written()?;
        if written != words {
            return Err(format!("typed {words:?}, and the box holds {written:?}"));
        }
        Ok(())
    }

    /// Ask as a person does: type, and press Enter.
    pub fn ask(&mut self, words: &str) -> Outcome {
        self.write(words)?;
        until("a Send that can be pressed", SOON, || {
            let found = self.call(json!({"call": "find", "target": "send"}))?;
            Ok(first(&found, &|node| {
                node["state"]["visible"] == true && node["state"]["disabled"] != true
            })
            .is_some())
        })?;
        self.call(json!({"call": "key", "keys": "enter"}))?;
        until("an empty message box", SOON, || {
            Ok(self.written()?.is_empty())
        })
    }

    /// Whether a reply is being written: only then is there a Stop.
    pub fn replying(&mut self) -> Outcome<bool> {
        self.has(json!("stop"))
    }

    /// The words drawn in the turn at `index`, a paragraph each, as a person
    /// reads down it.
    pub fn turn(&mut self, index: usize) -> Outcome<Vec<String>> {
        let tree = self.tree()?;
        let id = format!("turn-{index}");
        let texts = tree["texts"].as_array().into_iter().flatten();
        let inside = |text: &&Value| {
            let path = text["path"].as_str().unwrap_or_default();
            path.split('/').any(|part| part == id)
        };
        let mut texts: Vec<_> = texts.filter(inside).collect();
        let top = |text: &Value| text["bounds"]["y"].as_f64().unwrap_or_default();
        texts.sort_by(|a, b| top(a).total_cmp(&top(b)));
        let words = texts.iter().filter_map(|text| text["text"].as_str());
        Ok(words.map(|words| words.trim().to_owned()).collect())
    }

    /// Bring the app to the front, as a person's click does. The port's clicks
    /// do not, and the app takes an answer only from its active window.
    fn to_front(&self) -> Outcome {
        let id = self.app.id();
        let named = format!("first process whose unix id is {id}");
        let events =
            format!("tell application \"System Events\" to set frontmost of {named} to true");
        let running = "$.NSRunningApplication.runningApplicationWithProcessIdentifier";
        let direct = format!("ObjC.import('AppKit'); {running}({id}).activateWithOptions(3)");
        let ways: [&[&str]; 2] = [&["-e", &events], &["-l", "JavaScript", "-e", &direct]];
        for way in ways {
            let asked = Command::new("osascript").args(way).output();
            let said = asked.map(|out| String::from_utf8_lossy(&out.stderr).trim().to_owned());
            let front = until("the front", LOOK_AGAIN * 15, || {
                Ok(in_front().contains(&format!("\"pid\"={id}")))
            });
            if front.is_ok() {
                return Ok(());
            }
            println!("the app did not come to the front: {said:?}");
        }
        Err(format!("another app stays in front: {}", in_front()))
    }

    /// A small model may ask something back in place of a reply. Answer it in
    /// words, as a person would, and say whether there was anything to answer.
    pub fn answers_back(&mut self) -> Outcome<bool> {
        self.answers_with("Do as you think best, and ask me nothing more.")
    }

    /// Answer the open question with `words`, if there is one. An answer that
    /// is not taken fails the run, with what the window says about it.
    pub fn answers_with(&mut self, words: &str) -> Outcome<bool> {
        let own_words = json!({"role": "TextInput", "name": "Or write your own…"});
        let skip = json!({"role": "Button", "name": "Skip"});
        // A question with many choices is taller than its place, and its field
        // is under them: a person scrolls to it.
        let later = json!({"role": "Button", "name": "Not now"});
        if !self.has(own_words.clone())? && self.has(later.clone())? {
            println!("its question is long, and is scrolled to its end");
            let down =
                json!({"call": "act", "action": "scroll", "target": later, "delta": [0, -4000]});
            self.call(down)?;
        }
        let gone = if self.has(own_words.clone())? {
            println!("it asked something, and is answered in words");
            self.to_front()?;
            self.click(own_words.clone())?;
            self.call(json!({"call": "type", "text": words}))?;
            self.call(json!({"call": "key", "keys": "enter"}))?;
            own_words
        } else if self.has(skip.clone())? {
            println!("it asked something, which is skipped");
            self.click(skip.clone())?;
            skip
        } else {
            return Ok(false);
        };
        // A refused answer brings the card back, empty, so look for a while.
        let mut there = 0;
        for _ in 0..10 {
            std::thread::sleep(LOOK_AGAIN);
            there += usize::from(self.has(gone.clone())?);
        }
        match there {
            10 | 9 => Err("the answer to its question was not taken".to_owned()),
            _ => Ok(true),
        }
    }

    /// Wait for the whole reply of the turn at `index`, and read it.
    pub fn answered(&mut self, index: usize) -> Outcome<String> {
        let asked = Instant::now();
        until("a whole reply", REPLY, || {
            if self.answers_back()? {
                return Ok(false);
            }
            Ok(!self.replying()? && !self.reply(index)?.is_empty())
        })?;
        println!("a whole reply after {:.1} s", asked.elapsed().as_secs_f64());
        self.reply(index)
    }

    /// The words of the reply in the turn at `index`, a paragraph a line.
    /// The question's own are not among the words the window reports.
    pub fn reply(&mut self, index: usize) -> Outcome<String> {
        Ok(self.turn(index)?.join("\n"))
    }

    /// How many questions the open chat shows: each has one Copy prompt.
    pub fn questions(&mut self) -> Outcome<usize> {
        let tree = self.tree()?;
        let mut count = 0;
        every(&tree, &mut |node| {
            let copy = node["role"] == "Button" && node["name"] == "Copy prompt";
            count += usize::from(copy);
        });
        Ok(count)
    }

    /// The names of the chats listed beside the open one.
    pub fn listed(&mut self) -> Outcome<Vec<String>> {
        let tree = self.tree()?;
        let mut ids = Vec::new();
        every(&tree, &mut |node| {
            let id = node["id"].as_str().unwrap_or_default();
            if id.starts_with("chat-row-") && !id.starts_with("chat-row-menu-") {
                ids.push(id.to_owned());
            }
        });
        Ok(ids)
    }

    /// Open the one chat in the list.
    pub fn open_the_only_chat(&mut self) -> Outcome {
        let mut rows = Vec::new();
        until("one chat in the list", SOON, || {
            rows = self.listed()?;
            Ok(rows.len() == 1)
        })
        .map_err(|why| format!("{why}: {rows:?}"))?;
        self.click(json!(rows[0]))?;
        // The bar names the chat that is open; the turns have no element of
        // their own, only the words in them.
        self.shows(json!("chat-title-menu"), SOON)
    }

    fn quit(self) -> Outcome {
        let status = self.app.quit()?;
        match status.success() {
            true => Ok(()),
            false => Err(format!("the app ended with {status}")),
        }
    }

    /// End the app at once, as a crash or a forced quit does: it is told
    /// nothing and saves nothing.
    pub fn killed(self) -> Outcome {
        let id = self.app.id().to_string();
        let killed = Command::new("kill").args(["-KILL", &id]).status();
        match killed {
            Ok(status) if status.success() => Ok(()),
            Ok(status) => Err(format!("kill: {status}")),
            Err(e) => Err(e.to_string()),
        }
        // Dropping it waits for the end of the process.
    }
}

/// The name and process of the app in front.
fn in_front() -> String {
    let ask =
        "app=$(lsappinfo front); lsappinfo info -only pid $app; lsappinfo info -only name $app";
    let front = Command::new("sh").args(["-c", ask]).output();
    let said = front.map(|front| String::from_utf8_lossy(&front.stdout).replace('\n', " "));
    said.unwrap_or_else(|e| e.to_string())
}

fn last_lines(file: &Path) -> String {
    let text = std::fs::read_to_string(file).unwrap_or_default();
    let lines: Vec<_> = text.lines().collect();
    lines[lines.len().saturating_sub(40)..].join("\n")
}

/// Look until `holds`, and say what did not come when it never does.
pub fn until(what: &str, limit: Duration, mut holds: impl FnMut() -> Outcome<bool>) -> Outcome {
    let asked = Instant::now();
    while !holds()? {
        if asked.elapsed() > limit {
            return Err(format!("{what} did not come in {} s", limit.as_secs()));
        }
        std::thread::sleep(LOOK_AGAIN);
    }
    Ok(())
}

/// Call `see` with every object in `value`, from the top.
fn every<'a>(value: &'a Value, see: &mut dyn FnMut(&'a Value)) {
    match value {
        Value::Array(all) => all.iter().for_each(|one| every(one, see)),
        Value::Object(fields) => {
            see(value);
            fields.values().for_each(|one| every(one, see));
        }
        _ => {}
    }
}

fn first<'a>(value: &'a Value, is: &dyn Fn(&Value) -> bool) -> Option<&'a Value> {
    let mut found = None;
    every(value, &mut |node| {
        if found.is_none() && is(node) {
            found = Some(node);
        }
    });
    found
}
