use super::{Private, private_in};

const ROLLUP: &str = "55d0c0a00000-7ffd8a3f2000 ---p 00000000 00:00 0                          [rollup]
Rss:              463872 kB
Pss:              201244 kB
Shared_Clean:     301000 kB
Shared_Dirty:       2048 kB
Private_Clean:     10240 kB
Private_Dirty:    150584 kB
Referenced:       460000 kB
Anonymous:        150000 kB
Swap:                  0 kB
";

/// Code read from the disk is not memory the program holds: counted, it made the app look twice its size on Linux.
#[test]
fn what_a_process_wrote_is_held_and_its_pages_of_files_are_not() {
    let private = |held: u64, of_files: u64| Some(Private { held: held * 1024, of_files: of_files * 1024 });
    assert_eq!(private_in(ROLLUP), private(150_584, 10_240));
    assert_eq!(private_in("Private_Dirty: 1 kB\nPrivate_Clean: 2 kB\n"), private(1, 2), "in any order");
    assert_eq!(private_in("Private_Clean:\t0 kB\nPrivate_Dirty:\t0 kB"), private(0, 0));
}

/// A line missing, cut short, in another unit, or too large to count: no figure, rather than one that is wrong.
#[test]
fn a_rollup_that_cannot_be_read_whole_gives_no_figure() {
    for rollup in [
        "",
        "Private_Clean: 10 kB\n",
        "Private_Dirty: 10 kB\n",
        "Private_Clean: 10 kB\nPrivate_Dirty: 10\n",
        "Private_Clean: 10 kB\nPrivate_Dirty: 10 MB\n",
        "Private_Clean: -10 kB\nPrivate_Dirty: 10 kB\n",
        "Private_Clean: 1 0 kB\nPrivate_Dirty: 10 kB\n",
        "Private_Clean: kB\nPrivate_Dirty: 10 kB\n",
        "Private_CleanX: 10 kB\nPrivate_Dirty: 10 kB\n",
        "Private_Clean: 18014398509481984 kB\nPrivate_Dirty: 0 kB\n",
        "Private_Clean: 0 kB\nPrivate_Dirty: 18014398509481984 kB\n",
        "Private_Clean: 99999999999999999999 kB\nPrivate_Dirty: 0 kB\n",
    ] {
        assert_eq!(private_in(rollup), None, "{rollup:?}");
    }
}
