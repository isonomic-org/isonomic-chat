// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What has to hold of a screen wherever it is scrolled to: every control
//! has a name and is inside the window, no words are cut, every word stands
//! out from what is behind it, and the keyboard reaches every control.

use std::collections::BTreeSet;

use ui::base::test_support;
use ui::test::{ElementSnapshot, TestQueryExt as _};
use ui::{ElementId, Role, Window};

use crate::paint::Run;

/// What did not hold: the check's name and what it says.
pub type Wrong = BTreeSet<(&'static str, String)>;

/// Roles a person works with the pointer or the keyboard.
pub fn is_control(element: &ElementSnapshot) -> bool {
    use Role::*;
    matches!(
        element.role(),
        Some(
            Button
                | Switch
                | CheckBox
                | RadioButton
                | ComboBox
                | TextInput
                | MultilineTextInput
                | PasswordInput
                | SearchInput
                | SpinButton
                | Slider
                | Tab
                | Link
                | MenuItem
                | ListBoxOption
                | TreeItem
        )
    )
}

/// Whether the arrow keys go on to `element` from the one beside it, so
/// that Tab stops only once for all of them.
fn is_one_of_many(element: &ElementSnapshot) -> bool {
    use Role::*;
    matches!(element.role(), Some(Tab | RadioButton))
}

/// What an open menu or list offers. The arrow keys move the highlight
/// among these; Tab does not go there.
pub fn is_entry(element: &ElementSnapshot) -> bool {
    matches!(element.role(), Some(Role::MenuItem | Role::ListBoxOption))
}

/// What is behind the words of `entry`, in the frame `painted`.
pub fn ground<'a>(entry: &ElementSnapshot, painted: &'a [Run]) -> Option<&'a str> {
    let own = sides(entry.bounds());
    let run = painted.iter().find(|run| holds(&own, run))?;
    let pair = &run.contrast.as_ref()?.pair;
    pair.split_once(" on ").map(|(_, ground)| ground)
}

pub fn words(element: &ElementSnapshot) -> String {
    let id = element.path().last().map(ToString::to_string);
    format!(
        "{} {:?} ({})",
        element
            .role()
            .map_or("Nothing".into(), |role| format!("{role:?}")),
        element.label().unwrap_or_default(),
        id.unwrap_or_default()
    )
}

/// The part of the window a story looks at: all of it, or what is open
/// over the rest.
pub fn inside(path: &[ElementId], within: Option<&str>) -> bool {
    within.is_none_or(|name| path.iter().any(|id| id.to_string() == name))
}

fn sides(bounds: ui::Bounds<ui::Pixels>) -> [f64; 4] {
    [bounds.left(), bounds.top(), bounds.right(), bounds.bottom()]
        .map(|side| f64::from(f32::from(side)))
}

/// The checks of one frame.
pub fn frame(window: &Window, painted: &[Run], within: Option<&str>, wrong: &mut Wrong) {
    let width = f64::from(f32::from(window.viewport_size().width));
    let out = |[left, _, right, _]: [f64; 4]| left < -0.5 || right > width + 0.5;
    let all = window.elements();
    let controls = all
        .iter()
        .filter(|e| is_control(e) && inside(e.path(), within));
    let mut paths = BTreeSet::new();
    for control in controls {
        // A test finds it again by its id, one that nothing else on the
        // screen has: a name, or its number among a fixed few, as tabs.
        let id = control.path().last();
        let own = matches!(
            id,
            Some(ElementId::Name(_) | ElementId::NamedInteger(..) | ElementId::NamedChild(..))
        ) || is_one_of_many(control) && matches!(id, Some(ElementId::Integer(_)));
        let path: Vec<String> = control.path().iter().map(ToString::to_string).collect();
        if !own || !paths.insert(path) {
            wrong.insert(("identified", words(control)));
        }
        if control.label().unwrap_or_default().trim().is_empty() {
            wrong.insert(("named", words(control)));
        }
        if out(sides(control.bounds())) {
            wrong.insert(("inside_the_window", words(control)));
        }
    }
    for text in test_support::texts(window) {
        if text.visible() && inside(text.path(), within) && out(sides(text.bounds())) {
            wrong.insert(("inside_the_window", format!("{:?}", text.text())));
        }
    }
    // What answers a click has to say what it is.
    for element in all
        .iter()
        .filter(|e| e.visible() && inside(e.path(), within))
    {
        if element.shows_pointer() && element.role().is_none() {
            wrong.insert(("has_a_role", words(element)));
        }
    }
    let pale = let_off(&all);
    for run in painted {
        // What lies behind a dialog's veil is not what the story is about.
        if within.is_some() && run.veiled {
            continue;
        }
        // A line that ends in an ellipsis is cut on purpose.
        if run.cut && !run.text.contains('…') {
            wrong.insert(("no_cut_text", format!("{:?}", run.text)));
        }
        // Read back from whole pixels, so half a pixel is let off.
        let least = if run.size >= 23.5 { 3. } else { 4.5 };
        if let Some(contrast) = &run.contrast
            && contrast.ratio < least
            && !pale.iter().any(|bounds| holds(bounds, run))
        {
            wrong.insert((
                "contrast",
                format!("{:?} {} at {:.1}", run.text, contrast.pair, contrast.ratio),
            ));
        }
    }
}

/// Where words may be pale: a control that is off, and the hint in an
/// empty field.
fn let_off(all: &[ElementSnapshot]) -> Vec<[f64; 4]> {
    let field = |e: &&ElementSnapshot| {
        use Role::*;
        let field = matches!(
            e.role(),
            Some(TextInput | MultilineTextInput | PasswordInput | SearchInput | ComboBox)
        );
        field && e.value().unwrap_or_default().is_empty()
    };
    all.iter()
        .filter(|e| e.disabled() == Some(true) || field(e))
        .map(|e| sides(e.bounds()))
        .collect()
}

fn holds([left, top, right, bottom]: &[f64; 4], run: &Run) -> bool {
    let middle = run.bounds[1] + run.bounds[3] / 2.;
    let level = *top <= middle && middle <= *bottom;
    level && left - 1. <= run.bounds[0] && run.bounds[0] <= *right
}

/// The element that has the keyboard, the innermost one that says so.
/// `focused()` panics for an element whose focus the kit could not see, so
/// what it would say is read from how the element is written out.
pub fn focused(window: &Window) -> Option<ElementSnapshot> {
    if !test_support::has_observed_focus(window, &[]) {
        return None;
    }
    window
        .elements()
        .into_iter()
        .filter(|e| format!("{e:?}").contains("focused: Some(true)"))
        .max_by_key(|e| e.path().len())
}

/// Whether the kit could not see how `control` takes the keyboard, so that
/// it never says it has it.
fn is_silent(control: &ElementSnapshot) -> bool {
    format!("{control:?}").contains("<binding missed>")
}

/// The controls on show that Tab did not reach. `unnamed` is how often Tab
/// stopped where no control said it had the keyboard: the silent ones can
/// only be counted against those.
pub fn missed(
    window: &Window,
    reached: &[ElementSnapshot],
    unnamed: usize,
    within: Option<&str>,
    wrong: &mut Wrong,
) {
    let mut silent = Vec::new();
    for control in window.elements() {
        let judged = is_control(&control)
            && inside(control.path(), within)
            && control.visible()
            && control.disabled() != Some(true);
        if !judged {
            continue;
        }
        let own = control.path();
        let found = reached.iter().any(|seen| {
            let seen = seen.path();
            seen.starts_with(own) || own.starts_with(seen)
        });
        let beside = is_one_of_many(&control)
            && reached
                .iter()
                .any(|seen| seen.role() == control.role() && related(seen.path(), own));
        if found || beside {
            continue;
        }
        match is_silent(&control) {
            true => silent.push(words(&control)),
            false => _ = wrong.insert(("reachable", words(&control))),
        }
    }
    // Which of them was missed cannot be told, so each is named: a mark for
    // one kind on file does not hide another.
    if silent.len() > unnamed {
        for words in silent {
            wrong.insert(("reachable", format!("{words}, or one that is as silent")));
        }
    }
}

/// Whether two elements are in one group.
fn related(a: &[ElementId], b: &[ElementId]) -> bool {
    let shared = a.iter().zip(b).take_while(|(a, b)| a == b).count();
    shared > 0 && shared + 2 >= a.len().min(b.len())
}
