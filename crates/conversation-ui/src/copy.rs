// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The words a conversation view shows. The app that mounts it may replace
//! any of them.

use ui::SharedString;

/// Every string the conversation view shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConversationCopy {
    /// Finding words in the conversation.
    pub find: crate::FindCopy,
    /// The empty composer's placeholder.
    pub placeholder: SharedString,
    /// The status while the host works before the first words.
    pub thinking: SharedString,
    /// The reasoning row once the reply is written, when its time is unknown.
    pub thought: SharedString,
    /// The reasoning row after about one second.
    pub thought_second: SharedString,
    /// The reasoning row after some seconds; `{n}` is the count.
    pub thought_seconds: SharedString,
    /// The reasoning row after about one minute.
    pub thought_minute: SharedString,
    /// The reasoning row after some minutes; `{n}` is the count.
    pub thought_minutes: SharedString,
    /// The continue button under a reply that stopped early.
    pub continue_label: SharedString,
    /// The note under a reply the person stopped.
    pub stopped: SharedString,
    /// The note under a reply the output limit cut short.
    pub truncated: SharedString,
    /// The note under a reply that ended without a word.
    pub empty_reply: SharedString,
    /// Shown for a failure the host gave no words for.
    pub failed: SharedString,
    /// Shown for a refusal the host gave no words for.
    pub refused: SharedString,
    /// The note under a turn a budget stopped.
    pub limited: SharedString,
    /// The label of a block this build cannot show.
    pub unknown: SharedString,
    /// The note under a turn some of whose events never arrived.
    pub incomplete: SharedString,
    /// The word in a preview's header, before the document's title.
    pub preview: SharedString,
    /// A preview's line when the view asked for something it may not have;
    /// `{what}` is what it asked for.
    pub preview_refused: SharedString,
    /// A preview's line when its document has one problem.
    pub preview_problem: SharedString,
    /// A preview's line when its document has `{n}` problems.
    pub preview_problems: SharedString,
    /// The button on a preview that is not drawn live, to draw it.
    pub show_preview: SharedString,
    /// A preview whose document could not be read.
    pub preview_failed: SharedString,
    /// The word in a map's header, before the title of its places.
    pub map: SharedString,
    /// A map's line when its places are not a document it can read.
    pub map_unreadable: SharedString,
    /// The button that sends a failed prompt again.
    pub try_again: SharedString,
    /// The copy button's name, under a prompt and a reply.
    pub copy: SharedString,
    /// The copy button under a prompt.
    pub copy_prompt: SharedString,
    /// The copy button in a code block.
    pub copy_code: SharedString,
    /// The edit button under a prompt.
    pub edit: SharedString,
    /// The name of the field that edits a prompt.
    pub edit_field: SharedString,
    /// Keep the edited prompt and send it as a new version.
    pub save: SharedString,
    /// Close the edit field and keep the prompt.
    pub cancel: SharedString,
    /// The note while the host retries after a transient error.
    pub retrying: SharedString,
    /// The note while the connection to the host is being restored.
    pub reconnecting: SharedString,
    /// The note while the app a tool needs is away.
    pub awaiting_client: SharedString,
    /// The note when the session takes no more input.
    pub closed: SharedString,
    /// A conversation whose log could not be read when it was opened.
    pub load_failed: SharedString,
    /// Hide the status bar.
    pub dismiss: SharedString,
    /// Write a stopped reply again.
    pub retry: SharedString,
    /// Carry on with a stopped reply.
    pub resume: SharedString,
    /// Stop the reply being written.
    pub stop: SharedString,
    /// A tool call's row while it waits for the person's approval.
    pub tool_waiting: SharedString,
    /// A tool call's row once the person denied it.
    pub tool_denied: SharedString,
    /// A tool call's row once the reply was stopped before it ran.
    pub tool_stopped: SharedString,
    /// The summary of a call that took too long.
    pub tool_timed_out: SharedString,
    /// A tool call's row once its turn ended with no result for it.
    pub tool_no_result: SharedString,
    /// The status bar while a call waits for the person's approval.
    pub waiting_approval: SharedString,
    /// The status bar's button that brings that approval into sight.
    pub show_approval: SharedString,
    /// An approval card's title; `{name}` is the operation or tool.
    pub approval_title: SharedString,
    /// The title of an approval that gates no tool call.
    pub approval_lone: SharedString,
    /// The label of the connection on an approval card.
    pub approval_app: SharedString,
    /// The label of the operation on an approval card.
    pub approval_tool: SharedString,
    /// Allow the call.
    pub allow: SharedString,
    /// Deny the call.
    pub deny: SharedString,
    /// The picked model is not one this app may use.
    pub model_denied: SharedString,
    /// The picked model does not exist.
    pub model_unknown: SharedString,
    /// The picked model is not installed yet.
    pub model_unavailable: SharedString,
    /// A message given back unsent: another conversation opened while its
    /// own was being started.
    pub send_returned: SharedString,
    /// The same, in a read-only view, where there is nowhere to type:
    /// `{text}` is the message, shown here instead.
    pub send_returned_read_only: SharedString,
    /// An answer that was refused, above its card; `{reason}` is why.
    pub answer_refused: SharedString,
    /// Under the person's own words, offered again on that card.
    pub answer_again: SharedString,
    /// A message that could not be kept to wait for the reply, given back.
    pub not_waiting: SharedString,
    /// A message that waited, and may have been sent or not when the app
    /// went away: `{text}` is the message.
    pub not_sent: SharedString,
    /// About the files that go with a message.
    pub files: crate::FilesCopy,
    /// The row of a folder listing.
    pub files_list: SharedString,
    /// The row of a file read.
    pub files_read: SharedString,
    /// The row of a search of names or text.
    pub files_search: SharedString,
    /// The row of a file written.
    pub files_write: SharedString,
    /// The row of a file edited.
    pub files_edit: SharedString,
    /// The row of a file or folder moved.
    pub files_move: SharedString,
    /// The row of a file or folder moved to the Trash.
    pub files_trash: SharedString,
    /// A move's target: `{from}` and `{to}`.
    pub files_moved: SharedString,
    /// The top of the linked folders, as a row's target.
    pub files_linked: SharedString,
    /// A file read from a later line: `{path}` and `{line}`.
    pub files_from_line: SharedString,
    /// A search's target: `{query}` and `{place}`.
    pub files_search_in: SharedString,
    /// Who asks in a tool kit's permission prompt.
    pub permission_who: SharedString,
    /// A kit call's row once allowed for that call only.
    pub allowed_once: SharedString,
    /// A kit call's row once allowed for the rest of this conversation.
    pub allowed_chat: SharedString,
    /// A kit call's row once allowed until revoked.
    pub allowed_always: SharedString,
    /// Sends a picked time or period.
    pub send_answer: SharedString,
    /// The row of a skill the model loaded.
    pub skill_view: SharedString,
    /// The row of a search of the skills.
    pub skill_search: SharedString,
    /// The row of a skill the model proposed to save.
    pub skill_save: SharedString,
    /// A skill that ships with the app.
    pub skill_bundled: SharedString,
    /// A skill of the app's own.
    pub skill_app: SharedString,
    /// A skill the person wrote or added.
    pub skill_personal: SharedString,
    /// The status while a question waits for the person.
    pub waiting_answer: SharedString,
    /// An asked question's row, when the person gave no answer.
    pub not_answered: SharedString,
    /// An ask's row, when the person skipped it.
    pub ask_skipped: SharedString,
    /// An ask's row, when the person wrote something else instead.
    pub ask_moved_on: SharedString,
    /// An ask's row, when no answer came in time.
    pub ask_expired: SharedString,
    /// Skips an ask.
    pub skip_answer: SharedString,
    /// Opens a call's detail beside the conversation.
    pub open_detail: SharedString,
    /// Closes it.
    pub close_detail: SharedString,
    /// A table the model showed with no rows.
    pub empty_table: SharedString,
    /// The typed confirm dialog's title for a call that cannot be undone;
    /// `{name}` is the call's operation or tool.
    pub typed_title: SharedString,
    /// What the person types when a call names nothing to type.
    pub typed_word: SharedString,
    /// The approval card's title for several calls at once; `{count}` is
    /// how many, `{name}` their tool.
    pub batch_title: SharedString,
    /// One call's line on that card; `{n}` counts from one.
    pub batch_call: SharedString,
    /// A card's button for picking it.
    pub pick: SharedString,
    /// The mark on the card the person picked.
    pub picked: SharedString,
    /// The person's message when they pick a card; `{title}` is its title.
    pub picked_message: SharedString,
    /// The person's message when they accept a suggestion.
    pub accepted_message: SharedString,
    /// The line under a suggestion the person accepted.
    pub accepted: SharedString,
    /// A suggestion card's heading.
    pub suggestion: SharedString,
    /// Approves a draft as it is.
    pub review_approve: SharedString,
    /// Opens a draft for editing.
    pub review_edit: SharedString,
    /// Sends the edited draft.
    pub review_send_edit: SharedString,
    /// Rejects a draft.
    pub review_reject: SharedString,
    /// The label of a review's draft on the plain question card.
    pub review_draft: SharedString,
}

impl Default for ConversationCopy {
    fn default() -> Self {
        Self {
            placeholder: "Reply…".into(),
            thinking: "Thinking".into(),
            thought: "Thought".into(),
            thought_second: "Thought for 1 second".into(),
            thought_seconds: "Thought for {n} seconds".into(),
            thought_minute: "Thought for 1 minute".into(),
            thought_minutes: "Thought for {n} minutes".into(),
            continue_label: "Continue".into(),
            stopped: "You stopped this response".into(),
            truncated: "The reply reached its length limit.".into(),
            empty_reply: "The reply came back empty.".into(),
            failed: "Something went wrong. Try again.".into(),
            refused: "The model declined to answer this.".into(),
            limited: "Stopped at this conversation's limit.".into(),
            unknown: "Content this version can't show".into(),
            incomplete: "Part of this response couldn't be loaded".into(),
            preview: "Preview".into(),
            preview_refused: "Previews don't allow {what}.".into(),
            preview_problem: "1 problem in this view.".into(),
            preview_problems: "{n} problems in this view.".into(),
            show_preview: "Show preview".into(),
            preview_failed: "This preview couldn't be loaded.".into(),
            map: "Map".into(),
            map_unreadable: "These places couldn't be read.".into(),
            try_again: "Try again".into(),
            copy: "Copy".into(),
            copy_prompt: "Copy prompt".into(),
            copy_code: "Copy code".into(),
            edit: "Edit".into(),
            edit_field: "Edit message".into(),
            save: "Save".into(),
            cancel: "Cancel".into(),
            retrying: "Having trouble reaching the model. Trying again…".into(),
            reconnecting: "Reconnecting…".into(),
            awaiting_client: "Waiting for an app this chat needs to come back.".into(),
            closed: "This conversation can't continue. Start a new one.".into(),
            load_failed: "This chat couldn't load.".into(),
            dismiss: "Dismiss".into(),
            retry: "Retry".into(),
            resume: "Resume".into(),
            stop: "Stop".into(),
            tool_waiting: "Waiting for your answer".into(),
            tool_denied: "Denied".into(),
            tool_stopped: "Stopped before it ran".into(),
            tool_timed_out: "Timed out".into(),
            find: Default::default(),
            tool_no_result: "No result came back".into(),
            waiting_approval: "Waiting for your answer".into(),
            show_approval: "Show".into(),
            approval_title: "Allow {name}?".into(),
            approval_lone: "Allow this action?".into(),
            approval_app: "App".into(),
            approval_tool: "Action".into(),
            allow: "Allow".into(),
            deny: "Deny".into(),
            model_denied: "This app isn't allowed to use that model.".into(),
            model_unknown: "That model isn't available any more. Pick another.".into(),
            empty_table: "Nothing to show.".into(),
            files: Default::default(),
            files_list: "List folder".into(),
            files_read: "Read file".into(),
            files_search: "Search files".into(),
            files_write: "Write file".into(),
            files_edit: "Edit file".into(),
            files_move: "Move".into(),
            files_trash: "Move to Trash".into(),
            files_moved: "{from} \u{2192} {to}".into(),
            files_linked: "Linked folders".into(),
            files_from_line: "{path}, from line {line}".into(),
            files_search_in: "\u{201c}{query}\u{201d} in {place}".into(),
            permission_who: "The assistant".into(),
            allowed_once: "Allowed once".into(),
            allowed_chat: "Allowed for this chat".into(),
            allowed_always: "Allowed until you revoke it".into(),
            send_answer: "Send".into(),
            ask_skipped: "Skipped".into(),
            ask_moved_on: "Not answered: you wrote instead".into(),
            ask_expired: "No answer in time".into(),
            skip_answer: "Skip".into(),
            open_detail: "Open".into(),
            close_detail: "Close".into(),
            skill_view: "Use skill".into(),
            skill_search: "Search skills".into(),
            skill_save: "Save skill".into(),
            skill_bundled: "built in".into(),
            skill_app: "this app's".into(),
            skill_personal: "yours".into(),
            waiting_answer: "Waiting for your answer".into(),
            not_answered: "Not answered".into(),
            typed_title: "Allow {name}? This can't be undone.".into(),
            typed_word: "allow".into(),
            batch_title: "Allow {count} calls to {name}?".into(),
            batch_call: "Call {n}".into(),
            pick: "Choose".into(),
            picked: "Chosen".into(),
            picked_message: "I choose {title}.".into(),
            accepted_message: "I accept: {title}.".into(),
            accepted: "Accepted".into(),
            suggestion: "Suggestion".into(),
            review_approve: "Approve".into(),
            review_edit: "Edit".into(),
            review_send_edit: "Send edited".into(),
            review_reject: "Reject".into(),
            review_draft: "Draft".into(),
            model_unavailable: "That model isn't installed yet. Download it, or pick another."
                .into(),
            send_returned: "Your message wasn't sent because another conversation opened. \
                It's back where you type."
                .into(),
            send_returned_read_only: "Your message wasn't sent because another conversation \
                opened: \u{201c}{text}\u{201d}"
                .into(),
            answer_refused: "Your answer wasn't sent. {reason}".into(),
            answer_again: "What you wrote. Send it again.".into(),
            not_waiting: "Your message couldn't be kept to send later. It's back where you type."
                .into(),
            not_sent: "Not sent \u{b7} {text}".into(),
        }
    }
}

impl ConversationCopy {
    /// The typed confirm dialog's title for an operation or tool.
    pub fn typed_title(&self, name: &str) -> SharedString {
        self.typed_title.replace("{name}", name).into()
    }

    /// The approval card's title for `count` calls to `name`.
    pub fn batch_title(&self, count: usize, name: &str) -> SharedString {
        self.batch_title
            .replace("{count}", &count.to_string())
            .replace("{name}", name)
            .into()
    }

    /// One call's line on a batch's card, counting from one.
    pub fn batch_call(&self, n: usize) -> SharedString {
        self.batch_call.replace("{n}", &n.to_string()).into()
    }

    /// The person's message for picking the card titled `title`.
    pub fn picked_message(&self, title: &str) -> String {
        self.picked_message.replace("{title}", title)
    }

    /// The person's message for accepting the suggestion titled `title`.
    pub fn accepted_message(&self, title: &str) -> String {
        self.accepted_message.replace("{title}", title)
    }

    /// An approval card's title for an operation or tool.
    pub fn approve_title(&self, name: &str) -> SharedString {
        self.approval_title.replace("{name}", name).into()
    }

    /// The reasoning row's words for a reply that took `ms` to arrive:
    /// whole seconds (at least one) under a minute, then whole minutes.
    pub fn thought_for(&self, ms: Option<u64>) -> SharedString {
        let Some(ms) = ms else {
            return self.thought.clone();
        };
        let seconds = ms.div_ceil(1000).max(1);
        let (one, many, n) = if seconds < 60 {
            (&self.thought_second, &self.thought_seconds, seconds)
        } else {
            (
                &self.thought_minute,
                &self.thought_minutes,
                (seconds + 30) / 60,
            )
        };
        if n == 1 {
            one.clone()
        } else {
            many.replace("{n}", &n.to_string()).into()
        }
    }
}

impl ConversationCopy {
    /// A file read from a later line.
    pub fn from_line(&self, path: &str, line: u64) -> String {
        self.files_from_line
            .replace("{path}", path)
            .replace("{line}", &line.to_string())
    }

    /// A move's target.
    pub fn moved(&self, from: &str, to: &str) -> String {
        self.files_moved.replace("{from}", from).replace("{to}", to)
    }

    /// A search's target.
    pub fn search_in(&self, query: &str, place: &str) -> String {
        self.files_search_in
            .replace("{query}", query)
            .replace("{place}", place)
    }
}
