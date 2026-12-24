# Chat in the real app

Runs of Chat in the desktop app's check build: its real window, its real engine and one small model from the catalogue. They look at what only the real app can show, and use only what the window shows (ids, names, drawn words).

| Run | What must hold |
| --- | --- |
| `in-app.ask-quit-find` | A typed question gets a real reply. After a quit and a new start the chat is listed, the question and the reply are the same, and it goes on. |
| `in-app.killed-mid-reply` | The app is closed by force while a reply is being written. After a new start the question is there once, the reply is whole and starts with what was on screen, and the chat goes on. |

`.github/workflows/in-app.yml` plays them every night on free Macs, Apple silicon and Intel, with this repository's own commit in the app. When this repository pins another SDK or Isonomic UI than the app does, the two do not build together, and the commit the app pins is played instead; the run's summary says which it was. The app takes the editor this repository names, since two in one window stop it as it starts. A failed run leaves a picture of the window, its element tree and the logs in the run's artifact.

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
