// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the session can reach: the engine's own tools over things kept in
//! memory. A folder, connected apps and skills are there only in the
//! contexts that link them, as in the app.

use crate::data::{self, App, Context};
use harness_core::access::GrantAnswer;
use harness_core::future::{BoxFuture, ready};
use harness_core::*;
use harness_skills::catalog::Selection;
use harness_skills::{MemorySkills, Root, SkillKit, SkillStore};
use harness_toolkit::files::{FileSystem, MemoryFs};
use harness_toolkit::services::{Connection, Connections, Operation, ServiceError};
use harness_toolkit::{AskUser, ConnectorsKit, FilesKit, FixedZone, Now, PlanTool, Todo};
use harness_tools::{Kit, Tool, ToolCtx, ToolDone, ToolOutput};
use std::pin::pin;
use std::sync::Arc;
use std::task::{Context as Cx, Poll, Waker};

/// The app the sessions belong to.
pub const APP: &str = "chat";
/// The linked folder, as the person sees it.
pub const FOLDER: &str = "Atlas";
/// The most of a result the model is given, as on a standard machine.
const RESULT_CAP: usize = 8 * 1024;

/// The tools of one session.
pub struct World {
    tools: Vec<Arc<dyn Tool>>,
    /// The skills section of the system prompt.
    pub skills: Option<String>,
}

struct Apps(Vec<App>);

impl Connections for Apps {
    fn list(&self, _: &AppId) -> BoxFuture<'_, Vec<Connection>> {
        let one = |a: &App| {
            let can: Vec<&str> = a.can.iter().map(|c| c.name.as_str()).collect();
            Connection::new(&a.name.to_lowercase(), &a.name, &can)
        };
        ready(self.0.iter().map(one).collect())
    }

    fn operations(&self, _: &AppId, handle: &str) -> BoxFuture<'_, Vec<Operation>> {
        let app = self.0.iter().find(|a| a.name.to_lowercase() == handle);
        let can = app.map(|a| a.can.as_slice()).unwrap_or_default();
        let one = |c: &data::Can| {
            let field = |(k, v): (&String, &String)| {
                let about = Value::object([("description", Value::from(v.as_str()))]);
                (k.clone(), about)
            };
            let names = c.takes.keys().map(|k| Value::from(k.as_str())).collect();
            Operation {
                name: c.name.clone(),
                description: c.does.clone(),
                input_schema: Value::object([
                    ("type", Value::from("object")),
                    ("properties", Value::object(c.takes.iter().map(field))),
                    ("required", Value::Array(names)),
                ]),
                reads_only: false,
            }
        };
        ready(can.iter().map(one).collect())
    }

    fn call(
        &self,
        _: &AppId,
        _: &str,
        operation: &str,
        _: Value,
    ) -> BoxFuture<'_, Result<Value, ServiceError>> {
        ready(Ok(Value::from(format!("{operation}: done."))))
    }
}

/// The value of a future that waits for nothing: everything here is in
/// memory.
fn now<T>(future: impl Future<Output = T>) -> Result<T, String> {
    match pin!(future).poll(&mut Cx::from_waker(Waker::noop())) {
        Poll::Ready(value) => Ok(value),
        Poll::Pending => Err("a tool kept in memory did not finish at once".into()),
    }
}

impl World {
    /// What `context` links, for `session`.
    pub fn new(context: &Context, session: &SessionId) -> Result<Self, String> {
        let app = AppId::from(APP);
        let zone = Arc::new(FixedZone {
            name: "UTC".into(),
            offset_minutes: 0,
        });
        let mut tools: Vec<Arc<dyn Tool>> = vec![
            Arc::new(AskUser),
            Arc::new(Todo::default()),
            Arc::new(PlanTool::default()),
            Arc::new(Now::new(zone)),
        ];
        if !context.apps.is_empty() {
            let kit = ConnectorsKit::new(Arc::new(Apps(context.apps.clone())));
            tools.extend(Kit::tools(&*kit, &app, session, &SessionClass::Interactive));
        }
        let mut kits = Vec::new();
        if context.folder {
            let fs = MemoryFs::new();
            fs.link(APP, "f1", FOLDER, false);
            for f in data::folder() {
                fs.put("f1", &f.path, &f.text);
            }
            let kit = FilesKit::new(Arc::new(fs) as Arc<dyn FileSystem>);
            tools.extend(Kit::tools(&*kit, &app, session, &SessionClass::Interactive));
            kits.push("files".to_owned());
        }
        let mut skills = None;
        if context.skills {
            let store = MemorySkills::new();
            let mut listed = Vec::new();
            for s in data::skills() {
                let (name, does) = (&s.name, &s.does);
                let text = format!(
                    "---\nname: {name}\ndescription: {does}\n---\n1. Read what was given.\n2. {does}\n3. Show it.\n"
                );
                store.put(Root::Bundled, None, name, &text);
                if s.listed {
                    listed.push(s.name);
                }
            }
            let entries = listed.len();
            listed.push(Root::Bundled.as_str().to_owned());
            let kit = SkillKit::new(Arc::new(store) as Arc<dyn SkillStore>);
            let selection = Selection {
                sources: &listed,
                kits: &kits,
                entries,
                bytes: 2 * 1024,
            };
            let catalog = now(kit.catalog(&app, &selection))?;
            kit.open_with(session, &app, &catalog, &kits, true);
            tools.extend(kit.tools());
            skills = catalog.text;
        }
        Ok(Self { tools, skills })
    }

    /// The tools as the model is offered them.
    pub fn specs(&self) -> Vec<ToolSpec> {
        self.tools.iter().map(|t| t.spec()).collect()
    }

    fn tool(&self, name: &str) -> Option<&Arc<dyn Tool>> {
        self.tools.iter().find(|t| t.spec().name == name)
    }

    /// Run a call of one of these tools.
    pub fn run(&self, call: &ToolCall, cx: &ToolCtx) -> Result<ToolOutput, String> {
        let tool = self.tool(&call.tool).ok_or("no such tool")?;
        now(tool.call(&call.input, cx))
    }

    /// What a call on the folder or the skills would touch, and the
    /// person's standing answer: reading is allowed, a change asks first.
    pub fn resolve(
        &self,
        call: &ToolCall,
        spec: &ToolSpec,
        cx: &ToolCtx,
    ) -> Result<Result<(access::Access, GrantAnswer), ToolDone>, String> {
        let tool = self.tool(&call.tool).ok_or("no such tool")?;
        let access = tool.access(&call.input, cx).ok_or("nothing to resolve")?;
        let answer = match spec.effects.contains(&Effect::ModifiesData) {
            true => GrantAnswer::Ask,
            false => GrantAnswer::Allow,
        };
        Ok(now(access)?.map(|a| (a, answer)))
    }
}

/// What a tool is told of its call.
pub fn call_context(session: &SessionId, call: &ToolCall, now: Millis) -> ToolCtx {
    ToolCtx {
        session: session.clone(),
        app: AppId::from(APP),
        call: call.call.clone(),
        now,
        child: None,
        result_cap: Some(RESULT_CAP),
        turn: None,
        asker: None,
    }
}
