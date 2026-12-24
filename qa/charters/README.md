# Charters

A charter is one session of looking for what the stories miss: one area, one goal, by a person or a program that works the running app and watches what it does.

- A session is at most 150 actions and 30 minutes, on one charter.
- It works a test build with a scripted or a small local model, on a scratch account. Never a person's own chats.
- Read `qa/break-it.yaml` and the known faults in the screen stories first, and leave out what is there.
- What comes out is draft stories: the steps from a fresh start, what was expected, what happened. A draft becomes a test here, or an issue in the repository at fault, only after someone has made it happen again.
- Logs and pictures of a session stay out of this repository.

| Charter | Goal |
| --- | --- |
| [Chat with the keyboard only](keyboard.md) | Do everything a person does in Chat without touching the pointer. |
| [The worst text](worst-text.md) | Put the worst text you can into the composer and into every ask. |
| [Interrupt everything](interrupt.md) | Break in at every moment of a reply. |
| [Resize and rescale](resize.md) | Change the size of the window and of the text, and the theme, while things happen. |
| [Trouble for the engine and the model](engine-trouble.md) | Make the engine and the model fail at every step of a turn. |
| [The first chat on a fresh install](first-run.md) | Begin with nothing: no chats, no settings, no model. |
