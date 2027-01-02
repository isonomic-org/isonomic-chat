# Chat in the real app

Runs of Chat in the desktop app's check build: its real window, its real engine and one small model from the catalogue. They look at what only the real app can show, and use only what the window shows (ids, names, drawn words).

| Run | What must hold |
| --- | --- |
| `in-app.ask-quit-find` | A typed question gets a real reply. After a quit and a new start the chat is listed, the question and the reply are the same, and it goes on. |
| `in-app.answer-a-question` | A question the model puts on a card is answered in the person's own words, the answer is taken, and the reply goes on. |
| `in-app.killed-mid-reply` | The app is closed by force while a reply is being written. After a new start the question is there once, the reply is whole and starts with what was on screen, and the chat goes on. |
| `in-app.ten-at-once` | Ten chats are asked one after the other and at least five replies are open together. At least eight end by themselves (a small model can go round and round), and each of those holds its own numbers and none of the others', and reads the same when it is opened again. |
| `in-app.long-session` | Short questions, eight to a chat, for as long as `ISONOMIC_APP_MINUTES` says. After each chat the one before is opened and reads the same. Over two hours or more the app grows by less than 10% and 50 MB after the first half hour, and the last reply is there after a quit. |

`.github/workflows/in-app.yml` plays them every night on free Macs, Apple silicon and Intel, with this repository's own commit in the app; `long-session.yml` plays the session of about five hours every week, and it can be started by hand. A pull request plays ten minutes of it. When the app does not build with this commit (another SDK or Isonomic UI, or a change the app has not followed yet), the Chat it pins is played instead; the run's summary says which it was (`app.sh`). A failed run leaves a picture of the window, its element tree and the logs in the run's artifact.

If Desktop asks for permission to open Chat, the run fails and saves the window's picture and element tree. The run never answers this request. A run with Desktop's pinned Chat covers only that checkout. If the built checkouts differ from the selected Chat, Desktop or UI revisions, the run stops before playback.

## Known faults

A run that meets one goes on and says so in its log, since neither loses anything the person wrote:

- The app can start another engine while it quits, and leaves it running (the app's own).
- A reply joined in its middle is shown without its beginning until it ends (`docs/requests.md`, O39).
- A reply that is only "12." was drawn as nothing. Chat draws it since pull request 169; the app does once it takes that Chat. The long session asks nothing that is answered with a number alone.

## Run them

Never on a computer somebody works on: a window opens and takes the keyboard. It takes a checkout of isonomic-desktop beside this one, and its pinned siblings.

```text
cd ../isonomic-desktop && packaging/ci/prepare.sh --engine
export ISONOMIC_APP=$(qa/app/build.sh | tail -1)
export ISONOMIC_APP_MODEL=$(../isonomic-chat/qa/in-app/model.sh ../isonomic-inference /tmp/model)
cd ../isonomic-chat/qa/in-app
cargo test --locked -- --ignored --nocapture --test-threads=1
```

This crate is outside the workspace, since nothing else here needs the app beside it: format and lint it from its own folder.
