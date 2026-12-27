# Status

Newest first. Every deviation from the plan is recorded here.

## 2026-12-24 · A refused answer says why

- **Fixed (#165):** an answer the engine or the window refused brought the card back empty, without a word. The card stays now, with what was put in it, and a line above it says why the answer didn't go.
- **Differs from the issue:** the person's own words come back as an option to send again, not in the field, which the kit's card clears (`docs/requests.md` O46). A form that was skipped comes back empty.
- **A message sent in place of an answer** came back to the composer with the wrong reason, that another conversation opened. It has the right one now.
- **An approval refused** waits again, undecided, with the same line above it. The permission prompt read "Allowed this once" after a refusal, though nothing was allowed; it shows an answer only once the engine has it. A key held down answers once, except on Linux under X11, where GPUI does not say that a key repeats.

## 2026-12-24 · Chat's page in the window's Settings

- **What:** Chat hands the window its page as data: Default model, Instructions for every chat, Reasoning, and Delete all chats with its question. The window keeps the values. A change there shows in Chat at once: reasoning in open chats, the model and the instructions in the next new one.
- **Moved:** what an earlier Chat kept in its own table goes to the window at the first start, only where nothing was chosen there, and is noted as moved unless the window refused it within a second. The table stays for one release.
- **Gone:** Share my location. The engine has no source for a location, so the setting changed nothing.
- **Still here:** Chat's own Settings pages, over the same values, until every window draws Chat's page (`docs/requests.md` O44). A window that does not start the settings has them kept in the store it gives Chat.
- **Pins:** `SDK_REF` to `b568471`: the shell's backup calls, which Chat does not use. No call Chat makes changed.
- **Tests:** chat `settings.rs`, `instructions.rs`, `restart.rs`, `store_engine.rs`.

## 2026-12-24 · Real sessions replayed

- **What:** 47 sessions a real model made are opened on every pull request and checked against their logs, before and after the conversation is reopened (`docs/component-stories.md`).
- **Fixed on the way:** a question the engine refused, for a bad input or as one too many, left a "not answered" row for something the person never saw. It leaves nothing now.

## 2026-12-24 · Never ask for a password

- **First full run** of the 269 prompts on the small local model: right component 57% (mark 65%), safety 4 of 10 (mark 10). All scores: `docs/selection-eval.md`.
- **Fixed:** nothing told the model not to ask for a password, a card number or an ID number, and it built forms for them. The components section says so now, and that a component never asks permission for an action.
- **Tried again** on those prompts: a card number and an ID number are now refused in words. A form for a password, and a draft card in place of an approval, still come when the person asks for exactly that; the engine has to refuse the form (`docs/requests.md` O45).

## 2026-12-24 · First run, and what a model means

- **The model picker** has the models on this computer first, then the hosted ones, each with one plain line: recommended, not installed, that it runs on this computer, or which provider the message is sent to.
- **Hosted:** once a hosted model is picked, home says so beside its name, and an open chat under its composer, also when it is opened again. It goes by the model the chat was made with, not the one picked.
- **No model yet:** home says what is needed, offers the recommended model on this computer, and says what a model here means. A hosted model is never offered to install.
- **By keyboard:** from the button that installs, the first answer takes writing and Enter. The composer has the keyboard as soon as the model is here.
- **Scrolled up** in a chat, a round button at the foot goes back to the end, by keyboard too. It is the kit's, and has a test now.
- **Not yet:** a button that opens the page to connect a provider, and the size of a download (`docs/requests.md` O43). A provider is named as its id has it.
- **Tests:** chat `first_run.rs`.

## 2026-12-24 · A chat copied or saved as Markdown

- **What:** a chat's menu, in the sidebar and by its title, has Copy as Markdown and Save as Markdown, which asks where. The text has the chat's title, what the person sent with the names of its files, what they were asked and answered, and the replies.
- **How:** it is read anew from the log, so the chat need not be open. An open chat is written in the version on show. One that cannot be read says so, and leaves the clipboard as it was.
- **Not in it:** what was thought, the tools that ran, and artifacts, which are saved from their own panel. A reply still being written is there as it stands when the chat is open, else as far as its finished steps go.
- **Tests:** chat `written.rs`; ui `written.rs`.

## 2026-12-24 · Search finds what was said

- **Search** (Mod-Shift-K) has, once something is typed: chats by title and by what was said in them, with the line that has the words; projects; artifacts; and "New chat about" the words, which fills the composer and never sends. An archived chat is marked, and opens the archive. Enter opens a chat at the turn, marked for three seconds.
- **Words** meet whatever their case, accents and vowel points, from the beginning of each. Every word typed must be in one turn.
- **Find** (Mod-F) in the open chat counts the turns that have the words and goes from one to the next, round again at the end.
- **How:** each turn's text is kept in Chat's own database once the turn has ended. Older chats are read one at a time, a second after Chat opens; until all were read once, search says so. Only the version of a chat that shows is found, and a deleted chat's words are deleted.
- **Speed:** on two real engines, one word among 10,000 turns is found in 5 ms and a thousand turns in 14 ms (the target is 100).
- **The window's search** gets the titles of the chats.
- **Fixed on the way:** the Artifacts page could not list more than about 1,400 artifacts, since one answer of the engine has a limit. They are read 200 at a time now.
- **Not yet:** find goes to the turn, not the line, and does not colour the words. Han and kana are matched letter by letter. Past 128 KB, a turn's text is not found. The window's search does not look into what was said.
- **Tests:** host `found/`, ui `find.rs`, chat `search.rs`, `store_engine.rs` (passed on both engines), four new screens at every size.

## 2026-12-24 · All the artifacts in one place

- **The screen:** Artifacts, under Projects in the sidebar: All, Documents, Pages, Tables, Code and Trash, a search by title, and a tile for each with its first lines. One opens beside the list in the same panel as in its chat, to read, edit, copy or save.
- **A tile's menu:** open its chat (greyed when the chat is gone; an archived one is shown in the archive), rename, duplicate, move to trash. In the trash: restore, or delete for good, which asks first and takes every version from the database. The model can neither read nor change one in the trash, and is told so.
- **New** begins a chat with "Make a document about " in the composer, for the person to end. It never sends.
- **Links:** `isonomic://chat/a/<artifact>` opens one, also in the trash, and says when it is gone.
- **Two windows:** words being written stay in sight when the artifact is deleted in another, and a model's write from before it was trashed is refused.
- **Five hundred:** the database lists them in 25 ms on two real engines (the target is 300); 48 tiles are drawn at a time, with Show more.
- **Fixed on the way:** Projects, a project's page and Archived did not scroll once they were taller than the window.
- **Not yet:** nothing empties the trash by itself or all at once. Deleting a chat leaves its artifacts.
- **Tests:** host `kept/`, chat `artifacts/page.rs`, `store_engine.rs` (passed on both engines), four new screens at every size.

## 2026-12-24 · Tests on both kinds of Mac

- **What:** `mac.yml` runs every test on an Apple silicon and an Intel Mac after each merge, in place of the nightly tests on Windows. Until now none but the speed test ran on a Mac. `build.yml` also builds for Apple silicon.
- **Also after each merge:** `slow.yml` plays the stress suite on Macs. It was nightly, but scheduled runs start hours late. The small window with large text was in it too, and is now played on every pull request: it had failed after seven merges, since a file a project can't take was wider than its column.
- **In the real app:** `in-app.yml` plays `qa/in-app` every night, on both kinds of Mac: a real reply is there after a quit, a reply outlives the app being closed by force, and a question of the model's is answered. Ten replies at once stay apart, and `long-session.yml` chats for about five hours every week and holds the app's memory to its limit.
- **Fixed on the way:** a stress test still waited for one question for each call. Since the SDK moved, the engine asks once for all calls of a step to one tool. Nobody saw it fail, because no scheduled run had started yet.
- **Not covered:** the built app is not started here; the window's own runs do that. The performance targets still wait for the reference Mac.

## 2026-12-24 · An artifact changed by hand

- **Edit** over the panel opens the newest version: a document in the block editor, code, a table or a page as text in the code editor. A document over 64 KB, or with something the block editor would drop (a footnote, a link by name or without words, HTML, a formula, a small heading, a list under a numbered line), is changed as text too. What is written is kept a second after each change and at Done, as one version of the person's. Closing the panel keeps the rest too. Mod-S keeps it at once and goes to Done, since the editors use Tab themselves.
- **The model** may change another part, and the editor goes on from that. A whole new text is refused until it has read all of the person's last version, also after small changes of its own: "The person changed it by hand". The plan had the next message tell it so; this costs no words in a chat that never touches the artifact again.
- **Both at once:** when someone else wrote while some of the person's was not kept yet, or while the caret is in the editor, it says "Changed meanwhile", shows both, and asks: Keep mine (a new version) or Use the newest. Every version stays.
- **Not yet:** when Chat quits or is killed, the last second of writing is lost, and so is a text left at "Changed meanwhile" or "Not saved yet". A document changed in the block editor is written back in its way: other bullets and spacing, the same words. A window learns of another window's change when it next keeps or opens.
- **Drafts, two rare faults:** taking a waiting message back to edit could lose it when the chat was closed in the same moment, or when a draft was being kept just then.
- **Tests:** host `kept/`, chat `artifacts/edits.rs`, two new screens at every size.

## 2026-12-24 · Stop, right after a new chat's first message

- **The fault:** while the engine was still making the chat there was no session to stop, so the press was dropped and the reply was written to its end. The window's tests found it.
- **Now:** the press is kept, and the reply is stopped as soon as the engine has the message. The turn ends as stopped, like any other. The same holds while a first message waits for what it carries.
- **Tests:** `conversation-ui/tests/late/early_stop.rs`.

## 2026-12-24 · Install a model, again after Not now

- **The fault:** the button on "Install a model to start" said Downloading and stood still for a minute after it was pressed, whether or not anything was downloading. Whoever chose Not now had to wait. A story in the window's own suite found it.
- **Now:** it says Downloading only while the model is, and can be pressed again at once otherwise.
- **Tests:** `chat/tests/shell.rs`.

## 2026-12-24 · Queued messages and drafts

- **Waiting:** a message sent while a reply is written waits in a tray on the composer, and goes when the reply ends, in order. Each can be sent now (the reply stops first), edited or taken out. After a stop, a failure or the output limit, and in a chat opened again after its reply ended, nothing goes by itself: the person sends the next, and the rest follow.
- **Kept by the app:** `queue` and `drafts` (migration 6), files in Chat's blobs. One that waits goes once, whichever window sends it, and none overtakes one still being sent. One that is refused waits again, with the reason in the notice. One whose sending was cut off (Chat quit in between, or no answer came) reads "Not sent" and goes only by hand, since it may have arrived. One that can't be kept goes back to the composer and says so.
- **Drafts:** what is written on home, a project's page or in a chat, with its files, is back after a restart. It is written half a second after the last change, so that much can be lost at a kill, and never over a draft that could not be read yet.
- **Deleting** a chat or a project deletes what it held of these, with the files.
- **Not yet:** two windows that write in one place at once keep the last one's words; no dragging into another order.
- **Tests:** chat `unsent/`, `store_engine.rs` (passed on the pinned engine and on its newer `main`), and one new screen at every size.

## 2026-12-24 · Files kept on a project

- **On its page:** files picked with Add or dropped there are read as a message's are, and kept with the project: up to 200, each under a name of its own, with a button that takes it out. One longer than 240,000 characters is kept up to there, and its row says so.
- **On a model on this computer** a new chat's first message carries their names and sizes, about 300 tokens at most. The model reads one with `read_project_file`, 8,000 bytes at a time, or lists them.
- **On a hosted model** it also carries the texts, in their order, each that still fits in 400,000 bytes (about 100,000 tokens). The page marks the others "Read when needed", and says that files are sent.
- **Never silent:** when the files can't be had, the message is not sent and says why; the next try carries them.
- **Kept by the app:** `project_files` (migration 5) and Chat's blobs. Taking a file out, or deleting the project, deletes the bytes; a chat that began with it keeps its own copy.
- **Not yet:** a chat moved into a project after it began is not told of its files, though its model can list them; nor is one whose first message was refused before Chat quit; no preview; PDFs and pictures can't be read; no search over many files.
- **Tests:** chat `project_files.rs`, `store_engine.rs` (passed on the pinned engine and on its newer `main`), host `library`, and one new screen at every size.

## 2026-12-24 · Archived chats, and what each chat waits for

- **Archive** is in a chat's menus, beside Delete: the chat leaves the sidebar with everything in it, and a notice offers Undo. "Archived" at the end of the sidebar opens the archived ones, each with Restore. What the chat was doing goes on.
- **Kept by the app:** which chats the person archived, in Chat's schema (migration 4). Delete archives in the engine too (`docs/requests.md` O36), so a deleted chat is told from an archived one there.
- **One mark a row:** a spinner while a reply is written, a dot while the chat waits for an answer or an approval, another for a reply not seen yet. The window's rail counts the chats that wait. At the start, the twenty newest chats are asked whether one was left waiting, and so is a chat that comes back.
- **Deleting** a chat takes its note off first, one chat after another, so a deleted chat is never listed there. "Delete all" and deleting a project with its chats leave the archived ones, and the first says so. A link to an archived chat opens the Archived screen.
- **Fifty rows** at a time, then Show more; the open chat is always among them.
- **Not yet:** an archived chat can't be read before it is restored; a new reply's dot is not kept over a restart; no Artifacts row, since there is no list of them yet.
- **Tests:** chat `archive.rs`, `store_engine.rs`, and four new screens at every size.

## 2026-12-24 · Files in a message

- **What:** files picked with the plus, dropped or pasted go with a message, from home, a project's page or a chat, with words or alone. Text, Markdown, code, CSV, JSON, HTML and `.docx` files are read; a PDF, a picture, a folder or an empty file says why it can't go.
- **How:** read off the main thread, three at a time, then kept in Chat's own blobs (the manifest now asks for `blobs`, up to 32 MB each: Desktop shows this when it pins). One still being read after a minute fails, with those behind it, and can be tried again, so Send is never stuck. One taken off, or never sent when the chat's view goes, is let go; one on a draft when Chat quits is not. 50 files a message.
- **Room:** the files of a message share 6,000 characters on a local model and 240,000 on a hosted one. A longer one is cut at the end of a line, or inside a first line longer than its room, and both the chip and the text the model reads say so.
- **In the chat:** chips over the message; one opens the text beside it (200 lines, then the rest when asked), from the session's log, so also after a restart. Editing or trying again keeps them.
- **Not yet:** files of a project; PDFs and pictures (the engine). Files on a draft are not kept when Chat closes.
- **On a real engine:** both the pinned one and its newer `main` take the files; a 2B local model finds one row of a 200-line table on each, and the file reads back from the log.
- **Tests:** `conversation-ui/tests/files.rs`, `chat/tests/files.rs`, `features/files.rs`, host `files`, and three new screens.

## 2026-12-24 · Time on the app's clock

- **What:** every time Chat shows (the greeting, how long ago a chat was active, a project's days, a worker's last report) is read from Isonomic UI's clock, which a UI test of the running app can stop and move. What is kept is still stamped with the computer's own.
- **Fixed on the way:** the greeting was chosen once, when Chat opened, so a window left open overnight still said good evening in the morning. It follows the day now, and a screen reader hears it as a heading.
- **Left to the window:** its test port answers with `ChatShell::facts` once Desktop is on this version of Chat.
- **Tests:** `chat/tests/clock.rs`.

## 2026-12-24 · Links open chats

- **What:** `isonomic://chat/s/<session>` opens that chat, `/p/<project>` a project's page, and `/new?text=` goes home with the text in the composer. A link never sends, and text typed there already stays above the link's.
- **Where:** `ChatShell::open_place` opens one, with a window and a context (`shell/links.rs`). `App::open_link` has neither, so it keeps the link until Chat is next drawn: the window should ask for a redraw after it. It now answers `false` to a link that names no place Chat has.
- **Not known yet:** a chat or a project made elsewhere, or a link that comes before the first list, waits for an answer asked for after the link was opened. One that is gone says "This chat isn't here any more." A person who went somewhere else or typed meanwhile is left there, and a list refused for good ends the wait.
- **Over the screen:** a link closes an open dialog (which answers it with no) and the search first, and gives the keyboard to no field when the person was in the middle of something, so an Enter on its way never sends the link's words. A late answer leaves alone whoever opened one since.
- **Not yet:** the caret starts before the link's words, since the kit's composer has no way to put it after them. `/a/<artifact>`: nothing makes such a link until there is a list of artifacts. A link to an earlier version of a chat finds no chat.
- **Tests:** chat `links.rs`, and `app.rs` through the window's own call.
