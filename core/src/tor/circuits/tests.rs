use super::{super::*, *};

const MS: Duration = Duration::from_millis(1);
const ALL: [Purpose; 3] = [Purpose::Proton, Purpose::Quad9, Purpose::Page];

/// Tor as it stands before it starts, in a folder of its own: it never goes to the network.
fn tor(name: &str) -> (Tor, std::path::PathBuf) {
    let folder = std::env::temp_dir().join(format!("pml-tor-{name}-{}", std::process::id()));
    let door = "127.0.0.1:1".parse().unwrap();
    (Tor::made(&folder, arti_client::BootstrapBehavior::Manual, door).unwrap(), folder)
}

fn hops() -> Vec<Hop> {
    vec![Hop { country: "CH".to_string(), address: "192.0.2.1".to_string() }]
}

/// Five slow answers from Proton: what `judge` is then asked with.
fn found_slow(tor: &Tor) -> u64 {
    (0..5).find_map(|_| tor.heard_back(Duration::from_secs(9))).expect("five slow answers were not enough")
}

/// Whether each purpose has got a new client, and has been told, since `before`.
fn renewed(tor: &Tor, before: &[(Client, watch::Receiver<u64>)]) -> Vec<bool> {
    ALL.iter()
        .zip(before)
        .map(|(purpose, (client, cut))| {
            let other = !Arc::ptr_eq(client, &tor.circuits.client(*purpose));
            assert_eq!(other, cut.has_changed().unwrap(), "{purpose:?}: new circuits and the cut must come together");
            other
        })
        .collect()
}

fn now(tor: &Tor) -> Vec<(Client, watch::Receiver<u64>)> {
    ALL.iter().map(|purpose| (tor.circuits.client(*purpose), tor.circuits.follow(*purpose))).collect()
}

/// A slow circuit to Proton costs only Proton's connections: a person in the middle of Proton's check keeps the page.
#[tokio::test]
async fn a_slow_circuit_renews_the_way_to_proton_alone() {
    let (tor, folder) = tor("judged");
    tor.reached_over(hops(), &tor.cuts_to_proton());
    let (before, asked) = (now(&tor), found_slow(&tor));
    tor.judge(asked, Some(Duration::from_secs(1)));
    assert_eq!(renewed(&tor, &before), [true, false, false]);
    assert!(tor.status().circuit.is_empty() && tor.status().hops.is_empty());
    let _ = std::fs::remove_dir_all(folder);
}

#[tokio::test]
async fn a_slow_network_renews_nothing() {
    let (tor, folder) = tor("network");
    tor.reached_over(hops(), &tor.cuts_to_proton());
    let (before, asked) = (now(&tor), found_slow(&tor));
    for quad9 in [None, Some(Duration::from_secs(7))] {
        tor.judge(asked, quad9);
        assert_eq!(renewed(&tor, &before), [false; 3], "{quad9:?}");
    }
    assert_eq!(tor.status().hops, hops());
    let _ = std::fs::remove_dir_all(folder);
}

/// The person renewed the circuits while Quad9 was being asked: the answer is about circuits that are gone.
#[tokio::test]
async fn an_answer_about_circuits_given_up_since_renews_nothing() {
    let (tor, folder) = tor("late");
    let asked = found_slow(&tor);
    tor.new_circuits();
    let before = now(&tor);
    tor.judge(asked, Some(Duration::from_secs(1)));
    assert_eq!(renewed(&tor, &before), [false; 3]);
    let _ = std::fs::remove_dir_all(folder);
}

#[tokio::test]
async fn new_circuits_renew_every_way() {
    let (tor, folder) = tor("all");
    tor.reached_over(hops(), &tor.cuts_to_proton());
    let before = now(&tor);
    tor.new_circuits();
    assert_eq!(renewed(&tor, &before), [true; 3]);
    assert!(tor.status().circuit.is_empty() && tor.status().hops.is_empty());
    let _ = std::fs::remove_dir_all(folder);
}

/// The window shows the circuit in use, and never one that was given up while the stream over it was being built.
#[tokio::test]
async fn a_circuit_given_up_is_not_shown() {
    let (tor, folder) = tor("shown");
    let cut = tor.cuts_to_proton();
    tor.reached_over(hops(), &cut);
    assert_eq!((tor.status().circuit, tor.status().hops), (vec!["CH".to_string()], hops()));
    tor.new_circuits();
    tor.reached_over(hops(), &cut);
    assert!(tor.status().circuit.is_empty() && tor.status().hops.is_empty());
    let _ = std::fs::remove_dir_all(folder);
}

/// Circuits given up while a stream is built over them: the stream is built again, over new ones, in the time left.
#[tokio::test]
async fn what_was_built_over_circuits_given_up_is_built_again() {
    let cuts = watch::Sender::new(0);
    let mut cut = cuts.subscribe();
    let mut given = Vec::new();
    let built = uncut(MS * 5000, &mut cut, |left| {
        given.push(left);
        let (first, cuts) = (given.len() == 1, &cuts);
        async move {
            tokio::time::sleep(MS * 50).await;
            if first {
                cuts.send_modify(|count| *count += 1);
            }
            Ok(if first { "over the old" } else { "over the new" })
        }
    })
    .await;
    assert_eq!(built.ok(), Some("over the new"));
    assert!(given.len() == 2 && given[0] > MS * 4500 && given[1] + MS * 50 <= given[0], "{given:?}");
    assert!(!cut.has_changed().unwrap());
    cuts.send_modify(|count| *count += 1);
    assert!(cut.has_changed().unwrap(), "a cut after the stream was built is not seen by whoever uses it");
}

/// A stream that would never be ready over the old circuits is not waited for to its end.
#[tokio::test]
async fn a_cut_ends_a_building_that_hangs() {
    let cuts = watch::Sender::new(0);
    let mut cut = cuts.subscribe();
    let mut times = 0;
    let building = uncut(MS * 5000, &mut cut, |_| {
        times += 1;
        let hangs = times == 1;
        async move { if hangs { std::future::pending().await } else { Ok("over the new") } }
    });
    let cutting = async {
        tokio::time::sleep(MS * 50).await;
        cuts.send_modify(|count| *count += 1);
    };
    let (built, ()) = tokio::time::timeout(MS * 2000, async { tokio::join!(building, cutting) }).await.unwrap();
    assert_eq!(built.ok(), Some("over the new"));
}

/// A cut from before the circuits were chosen is no reason to build again.
#[tokio::test]
async fn an_earlier_cut_changes_nothing() {
    let cuts = watch::Sender::new(0);
    let mut cut = cuts.subscribe();
    cuts.send_modify(|count| *count += 1);
    let mut builds = 0;
    let built = uncut(MS * 1000, &mut cut, |_| {
        builds += 1;
        async { Ok(()) }
    })
    .await;
    assert!(built.is_ok() && builds == 1, "{builds}");
}

#[tokio::test]
async fn nothing_is_built_once_tor_is_gone() {
    let cuts = watch::Sender::new(0);
    let mut cut = cuts.subscribe();
    drop(cuts);
    let built: Result<()> = uncut(MS * 1000, &mut cut, |_| std::future::pending()).await;
    assert!(built.is_err());
}
