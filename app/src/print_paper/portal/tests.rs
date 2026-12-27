use super::*;
use std::io::Read as _;

fn chosen(sides: Option<(f64, f64)>, orientation: Option<Orientation>) -> (f64, f64) {
    let setup = PageSetup {
        width: sides.map(|(width, _)| width),
        height: sides.map(|(_, height)| height),
        orientation,
        ..PageSetup::default()
    };
    let paper = paper(&setup);
    (paper.width.round(), paper.height.round())
}

#[test]
fn the_paper_is_the_one_chosen_and_turned_as_chosen() {
    let letter = Some((215.9, 279.4));
    for upright in [None, Some(Orientation::Portrait), Some(Orientation::ReversePortrait)] {
        assert_eq!(chosen(letter, upright), (612.0, 792.0));
    }
    for turned in [Orientation::Landscape, Orientation::ReverseLandscape] {
        assert_eq!(chosen(letter, Some(turned)), (792.0, 612.0));
    }
    assert_eq!(chosen(None, None), (595.0, 842.0));
}

#[test]
fn the_file_is_read_from_its_beginning_and_lies_on_no_disk() {
    let mut file = in_memory(b"%PDF-1.7 and more").expect("a file");
    let mut read = String::new();
    file.read_to_string(&mut read).expect("words");
    assert_eq!(read, "%PDF-1.7 and more");
    let link = std::fs::read_link(format!("/proc/self/fd/{}", std::os::fd::AsRawFd::as_raw_fd(&file))).expect("a link");
    assert!(link.to_string_lossy().starts_with("/memfd:"), "{link:?}");
}
