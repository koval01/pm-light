use super::*;

#[test]
fn the_pace_is_a_persons_a_restless_hands_and_now_and_then_a_rest() {
    let mut random = StdRng::seed_from_u64(1);
    let pauses: Vec<u128> = (0..6000).map(|_| pause(&mut random).as_millis()).collect();
    let between = |from: u128, to: u128| pauses.iter().filter(|pause| (from..=to).contains(*pause)).count();
    assert!((1300..1700).contains(&between(20, 200)), "{}", between(20, 200));
    assert!((4000..4600).contains(&between(500, 2500)), "{}", between(500, 2500));
    assert!((140..260).contains(&between(8000, 15000)), "{}", between(8000, 15000));
    assert_eq!(between(20, 200) + between(500, 2500) + between(8000, 15000), pauses.len());
}

#[test]
fn one_seed_gives_one_run() {
    let run = |seed: u64| {
        let mut random = StdRng::seed_from_u64(seed);
        (0..50)
            .filter_map(|_| WEIGHTS.choose_weighted(&mut random, |(_, weight)| *weight).ok().map(|(action, _)| *action))
            .collect::<Vec<_>>()
    };
    assert_eq!(run(7), run(7), "a seed must repeat its run");
    assert_ne!(run(7), run(8));
}

/// A rush goes on by itself: none of its actions leaves anything open for the next to put away, and none starts
/// another rush.
#[test]
fn a_rush_is_only_of_actions_that_leave_nothing_open() {
    for action in RUSHED {
        assert!(matches!(action, Action::Step | Action::Scroll | Action::OpenMail | Action::Folder), "{action:?}");
    }
}

/// What the journal says came before the window was found minimised: the latest first, by fixed names alone.
#[test]
fn the_last_actions_are_named_latest_first() {
    assert_eq!(last_names(&[None, None, None]), "nothing");
    assert_eq!(last_names(&[Some(Action::Hide), None, None]), "Hide");
    assert_eq!(last_names(&[Some(Action::Step), Some(Action::Minimise), Some(Action::Print)]), "Step, Minimise, Print");
}
