//! TC-005-018 "Invented courses with faults from outside leave the messages of a QSO and their times
//! alone": the courses. The Hound's course with a Fox verifier that never answers is in
//! `tc_005_018_fox_verifier`.
//!
//! A QSO in FT4 runs on the assembled program while names, spots, reports, downloads, ExternalLogs
//! and pages do anything at any moment (`invented`), and every message of ours is compared with the
//! same QSO undisturbed (`play`). The OutsideThings are those of `outside`.
//!
//! A course is made from its number, so every run plays the same ones. One that breaks a rule is cut
//! down until nothing more can be left out, and printed with its number. The number alone plays it
//! again, in a program of its own, and after the courses before it where it breaks nothing alone:
//!
//! ```text
//! cargo test -p wsjt-rust-shack --test tc_005_018_invented_courses -- --nocapture qso course_17
//! ```

mod common;
#[path = "tc_005_018_invented_courses/invented.rs"]
mod invented;
#[path = "tc_005_018_invented_courses/outside.rs"]
mod outside;
#[path = "tc_005_018_invented_courses/play.rs"]
mod play;

use std::collections::BTreeMap;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::Instant;

use invented::{invent, Course, Stretch, IN_ONE_PROGRAM, KINDS};
use play::{Broken, Effect, Played, Player, References};

/// Whole programs, as many as 8, 16 or 24 threads have done at about the same time.
const COURSES: u64 = 48 * IN_ONE_PROGRAM;

/// So many broken courses say enough; no more is begun after them.
const BROKEN_ENOUGH: usize = 10;

/// Plays the course in the player's program. A panic counts as a broken rule, so that its course is
/// seen too; its message has been printed with its place.
fn played(player: &mut Player, course: &Course, references: &References) -> Played {
    let play = AssertUnwindSafe(|| player.play(course, Some(references)));
    catch_unwind(play).unwrap_or_else(|panic| {
        let text = panic.downcast_ref::<String>().map(String::as_str);
        let text = text.or_else(|| panic.downcast_ref::<&str>().copied());
        let text = text.unwrap_or("a panic without a text").to_owned();
        Played {
            broken: Some(Broken {
                rule: "the program goes on",
                what: text,
            }),
            sent: Vec::new(),
            effects: Vec::new(),
            log: player.log_so_far(),
        }
    })
}

/// The course in a program of its own.
fn played_alone(course: &Course, references: &References) -> Played {
    played(&mut Player::new(), course, references)
}

/// The course cut down until leaving out any one more thing would keep this rule.
fn cut_down(mut course: Course, rule: &str, references: &References) -> Course {
    let breaks = |less: &Course| {
        let broken = played_alone(less, references).broken;
        broken.is_some_and(|broken| broken.rule == rule)
    };
    while let Some(less) = course.shorter().into_iter().find(|less| breaks(less)) {
        course = less;
    }
    course
}

fn printed(number: u64, course: &Course, how: &str, played: &Played) -> String {
    let what = played.broken.as_ref().map_or("nothing", |b| &b.what);
    let stretch = course.stretch.words();
    let log = played.log.join("\n  ");
    format!(
        "course {number}, {how}: {stretch}, with {}\n  {log}\n  => {what}\n",
        course.his
    )
}

/// The rule the course of this number breaks alone, and the course cut down.
fn broken_alone(number: u64, references: &References) -> Option<(&'static str, String)> {
    let course = invent(number);
    let alone = played_alone(&course, references);
    let rule = alone.broken.as_ref()?.rule;
    let short = cut_down(course.clone(), rule, references);
    let how = if short == course {
        "as it is"
    } else {
        "cut down"
    };
    let again = played_alone(&short, references);
    // A course that breaks the rule only at times is given as it was seen.
    let text = match again.broken {
        Some(_) => printed(number, &short, how, &again),
        None => printed(
            number,
            &course,
            "which breaks the rule only at times",
            &alone,
        ),
    };
    Some((rule, text))
}

/// The course of this number, which breaks nothing alone, after the courses before it in its
/// program.
fn after_others(number: u64, references: &References) -> (Option<&'static str>, String) {
    let course = invent(number);
    let mut player = Player::new();
    let first = (number - 1) / IN_ONE_PROGRAM * IN_ONE_PROGRAM + 1;
    for before in first..number {
        let before = played(&mut player, &invent(before), references);
        if before.broken.is_some() {
            player = Player::new();
        }
    }
    let after = played(&mut player, &course, references);
    let how = "after the courses before it in its program, and not alone";
    match &after.broken {
        Some(broken) => (Some(broken.rule), printed(number, &course, how, &after)),
        None => (
            None,
            printed(number, &course, "which breaks nothing", &after),
        ),
    }
}

/// The course for the report of a broken rule, of the courses `seen` to break it: the first that
/// breaks it alone; where none does, the first of all.
fn reported(rule: &str, seen: &BTreeMap<u64, String>, references: &References) -> String {
    let alone = |number: &u64| {
        let (broken, text) = broken_alone(*number, references)?;
        (broken == rule).then_some(text)
    };
    if let Some(text) = seen.keys().find_map(alone) {
        return format!("the first that breaks it alone, {text}");
    }
    let (first, text) = seen.first_key_value().expect("a course broke the rule");
    let (broken, again) = after_others(*first, references);
    let text = if broken == Some(rule) { &again } else { text };
    format!("none breaks it alone; the first, {text}")
}

/// The number of `course_17` in the arguments of the test.
fn number_given() -> Option<u64> {
    let given = std::env::args().find_map(|argument| {
        let number = argument.strip_prefix("course_")?;
        Some(number.parse().expect("the number of a course"))
    });
    assert!(given != Some(0), "the first course is course_1");
    given
}

/// How often one kind of thing took effect.
#[derive(Debug, Clone, Copy, Default)]
struct Times {
    all: usize,
    in_transmission: usize,
    between_messages: usize,
    alone: usize,
    with_others: usize,
}

/// What all courses gave.
#[derive(Default)]
struct All {
    stretches: BTreeMap<Stretch, usize>,
    /// By the place in KINDS.
    times: BTreeMap<usize, Times>,
    at_the_same_moment: usize,
    /// For each broken rule the courses that broke it by their numbers, as they were seen.
    broken: BTreeMap<&'static str, BTreeMap<u64, String>>,
}

impl All {
    fn add(&mut self, number: u64, course: &Course, played: &Played) {
        *self.stretches.entry(course.stretch).or_default() += 1;
        let effects = &played.effects;
        let is_open_with = |one: &Effect, other: &Effect| {
            one.kind != other.kind && one.from_ms <= other.to_ms && other.from_ms <= one.to_ms
        };
        for effect in effects {
            let times = self.times.entry(effect.kind).or_default();
            let with_others = effects.iter().any(|other| is_open_with(effect, other));
            times.all += 1;
            times.in_transmission += usize::from(effect.in_transmission);
            times.between_messages += usize::from(effect.between_messages);
            times.alone += usize::from(course.things.len() == 1);
            times.with_others += usize::from(with_others);
        }
        let mut pairs = effects.windows(2);
        self.at_the_same_moment += usize::from(pairs.any(|p| p[0].from_ms == p[1].from_ms));
        if let Some(broken) = &played.broken {
            let text = printed(number, course, "as it was seen", played);
            let seen = self.broken.entry(broken.rule).or_default();
            seen.insert(number, text);
        }
    }

    /// Every kind of thing with how often it took effect.
    fn kinds(&self) -> impl Iterator<Item = (&'static str, Times)> + '_ {
        let times = |at| self.times.get(&at).copied().unwrap_or_default();
        let kinds = KINDS.into_iter().enumerate();
        kinds.map(move |(at, kind)| (kind, times(at)))
    }

    fn print(&self) {
        for (stretch, times) in &self.stretches {
            println!("{times:5} times {}", stretch.words());
        }
        println!("  all  sending  between  alone  with others");
        for (kind, t) in self.kinds() {
            let (all, sending, between) = (t.all, t.in_transmission, t.between_messages);
            let (alone, others) = (t.alone, t.with_others);
            println!("{all:5} {sending:8} {between:8} {alone:6} {others:12}  {kind}");
        }
        let same = self.at_the_same_moment;
        println!("{same} courses with two of them at the same moment");
    }

    /// What never was.
    fn never(&self) -> Vec<String> {
        let stretches = Stretch::ALL.into_iter();
        let stretches = stretches.filter(|stretch| !self.stretches.contains_key(stretch));
        let stretches = stretches.map(|stretch| stretch.words().to_owned());
        let of_kind = |(kind, t): (&str, Times)| {
            let places = [
                ("during a transmission", t.in_transmission),
                ("between two messages", t.between_messages),
                ("alone", t.alone),
                ("with others", t.with_others),
            ];
            let never = places.into_iter().filter(|(_, times)| *times == 0);
            never
                .map(|(place, _)| format!("{kind} {place}"))
                .collect::<Vec<_>>()
        };
        let kinds = self.kinds().flat_map(of_kind);
        let same = (self.at_the_same_moment == 0).then(|| "two at the same moment".to_owned());
        stretches.chain(kinds).chain(same).collect()
    }
}

/// The undisturbed QSOs.
fn references() -> References {
    let lists = Course::every_undisturbed();
    std::thread::scope(|scope| {
        let programs = lists.iter();
        let programs = programs.map(|courses| scope.spawn(|| play::references(courses)));
        let programs: Vec<_> = programs.collect();
        let all = programs
            .into_iter()
            .flat_map(|p| p.join().expect("undisturbed"));
        all.collect()
    })
}

// A QSO is lost when we fall silent for one period, and the other station does not come back. Names,
// spots, reports, downloads, logs and pages are beside the QSO: whatever they do, also several at
// once and in the middle of a message, each message goes out as if they were not there, and the QSO
// is logged once.
// Proves: TC-005-018
#[test]
fn whatever_goes_wrong_beside_it_the_qso_runs_as_undisturbed_and_is_logged_once() {
    let begun = Instant::now();
    let references = references();
    if let Some(number) = number_given() {
        let (broken, text) = match broken_alone(number, &references) {
            Some((rule, text)) => (Some(rule), text),
            None => after_others(number, &references),
        };
        println!("{text}");
        assert!(
            broken.is_none(),
            "BROKEN RULE: {}\n{text}",
            broken.unwrap_or("")
        );
        return;
    }
    let all = Mutex::new(All::default());
    let next = AtomicU64::new(0);
    let broken_so_far = AtomicUsize::new(0);
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get().min(24));
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| loop {
                let first = next.fetch_add(1, Ordering::Relaxed) * IN_ONE_PROGRAM + 1;
                if first > COURSES {
                    return;
                }
                let mut player = None;
                for number in first..first + IN_ONE_PROGRAM {
                    if broken_so_far.load(Ordering::Relaxed) >= BROKEN_ENOUGH {
                        return;
                    }
                    let course = invent(number);
                    let played =
                        played(player.get_or_insert_with(Player::new), &course, &references);
                    let is_broken = played.broken.is_some();
                    let mut all = all.lock().expect("no thread stops within the lock");
                    all.add(number, &course, &played);
                    drop(all);
                    if is_broken {
                        // What a broken course has left is no part of the next one.
                        player = None;
                        broken_so_far.fetch_add(1, Ordering::Relaxed);
                    }
                }
            });
        }
    });
    let all = all.into_inner().expect("no thread stops within the lock");
    let played: usize = all.stretches.values().sum();
    println!("{played} courses in {} ms", begun.elapsed().as_millis());
    all.print();
    let reports = all.broken.iter().map(|(rule, seen)| {
        let (times, text) = (seen.len(), reported(rule, seen, &references));
        format!("BROKEN RULE: {rule}\nby {times} of {played} courses; {text}")
    });
    let reports: Vec<String> = reports.collect();
    assert!(
        reports.is_empty(),
        "whatever goes wrong beside it, a QSO runs as undisturbed and is logged once\n\n{}",
        reports.join("\n")
    );
    let never = all.never();
    assert!(
        never.is_empty(),
        "inconclusive: in {played} courses there never was {}",
        never.join(", nor ")
    );
}
