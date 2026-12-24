// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What every store of the turns' words must do: the one in memory here,
//! an app's database in the app's tests.

use conversation_host::found::{HITS, Mark, TURN_LIMIT, TextStore, TurnText, words};
use std::rc::Rc;
use std::time::Instant;

fn turn(turn: &str, seq: u64, body: &str) -> TurnText {
    TurnText {
        turn: turn.into(),
        seq,
        at: 1_000 + seq,
        body: body.into(),
    }
}

/// Turns are kept, kept anew, found by every word or its beginning, and
/// forgotten with their session. `again` is another window's.
pub async fn keeps_and_finds(store: Rc<dyn TextStore>, again: Rc<dyn TextStore>, id: &str) {
    let [one, two] = ["a", "b"].map(|end| format!("{id}-{end}"));
    let mark = Mark {
        seq: 9,
        changed: 77,
    };
    let first = vec![
        turn(
            "t1",
            2,
            "It's \"the\" Cr\u{e8}me BR\u{db}L\u{c9}E & 'co' \\ | !",
        ),
        turn(
            "t2",
            5,
            "\u{5e9}\u{5dc}\u{5d5}\u{5dd} \u{6771}\u{4eac}\u{90fd}",
        ),
    ];
    store.keep(&one, first, Some(mark)).await.expect("kept");
    let second = vec![turn("t1", 3, "The creme of the crop")];
    store.keep(&two, second, None).await.expect("kept");
    let marks = again.marks().await.expect("read");
    assert_eq!((marks.get(&one), marks.get(&two)), (Some(&mark), None));

    let find = async |typed: &str| {
        let hits = again.find(words(typed)).await.expect("found");
        let ours = hits.into_iter().filter(|hit| hit.session.starts_with(id));
        let ours = ours.map(|hit| (hit.session, hit.turn, hit.seq, hit.at));
        ours.collect::<Vec<_>>()
    };
    let in_one = (one.clone(), "t1".to_owned(), 2, 1_002);
    let in_two = (two.clone(), "t1".to_owned(), 3, 1_003);
    assert_eq!(
        find("creme").await,
        [in_two.clone(), in_one.clone()],
        "the newest first"
    );
    for typed in [
        "CR\u{c8}ME brul",
        "it's co",
        "brulee' | '",
        "\"the\" & brulee",
    ] {
        assert_eq!(find(typed).await, std::slice::from_ref(&in_one), "{typed}");
    }
    let other = (one.clone(), "t2".to_owned(), 5, 1_005);
    for typed in ["\u{5e9}\u{5dc}\u{5d5}", "\u{4eac}\u{90fd}"] {
        assert_eq!(find(typed).await, std::slice::from_ref(&other), "{typed}");
    }
    assert_eq!(find("creme nowhere").await, []);

    let hits = again.find(words("brulee")).await.expect("found");
    let hits: Vec<_> = hits.into_iter().filter(|hit| hit.session == one).collect();
    let bodies = again.bodies(hits).await.expect("read");
    assert!(
        bodies[0].1.starts_with("It's \"the\" Cr\u{e8}me"),
        "{bodies:?}"
    );

    // As much as a turn keeps, and a word longer than a database indexes.
    let long = format!(
        "{} gazebo {}",
        "\"\n".repeat(TURN_LIMIT / 2 - 3_000),
        "w".repeat(5_000)
    );
    let long = vec![turn("t3", 9, &long), turn("t4", 11, &long)];
    store.keep(&two, long, None).await.expect("kept, long");
    let found = find("gazebo").await;
    assert_eq!(found.len(), 2, "{found:?}");

    let anew = vec![turn("t1", 3, "Something else")];
    store.keep(&two, anew, None).await.expect("kept anew");
    assert_eq!(find("creme").await, [in_one]);
    store
        .forget(vec![one.clone(), two])
        .await
        .expect("forgotten");
    assert_eq!(find("creme").await, []);
    assert!(!again.marks().await.expect("read").contains_key(&one));
}

/// A word from the middle of an old one of ten thousand turns is found at
/// once, and a word that is in all of them gives no more than its share.
/// Answers how long the slower took, in milliseconds.
pub async fn finds_among_ten_thousand(store: Rc<dyn TextStore>, id: &str) -> u128 {
    let filler = "The plan for the week is to write the notes and read them again. ".repeat(12);
    let sessions: Vec<String> = (0..50).map(|n| format!("{id}-many-{n}")).collect();
    for (n, session) in sessions.iter().enumerate() {
        let turns = (0..200_u32).map(|at| {
            let seq = u64::from(at) + 1;
            let some = match (n, at) {
                (7, 101) => format!("{filler}the xylograph {filler}"),
                _ => format!("{filler}{filler}"),
            };
            turn(&format!("t{at}"), seq, &some)
        });
        store
            .keep(session, turns.collect(), None)
            .await
            .expect("kept");
    }
    let started = Instant::now();
    let rare = store.find(words("xylogr")).await.expect("found");
    let lines = store.bodies(rare.clone()).await.expect("read");
    let once = started.elapsed();
    assert_eq!((rare.len(), lines.len()), (1, 1));
    assert_eq!((&*rare[0].session, &*rare[0].turn), (&*sessions[7], "t101"));
    let started = Instant::now();
    let common = store.find(words("notes week")).await.expect("found");
    let most = started.elapsed();
    assert_eq!(common.len(), HITS);
    store.forget(sessions).await.expect("forgotten");
    println!("found one in {once:?}, {HITS} in {most:?}");
    once.max(most).as_millis()
}
