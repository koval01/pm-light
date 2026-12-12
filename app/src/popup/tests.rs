use super::*;

const PRIMARY: Area = Area { x: 0, y: 0, width: 1920, height: 1080 };

#[test]
fn opens_at_the_pointer_where_there_is_room() {
    assert_eq!(placed((400, 300), (200, 260), PRIMARY), (400, 300));
}

#[test]
fn flips_to_the_other_side_near_the_edges_of_the_screen() {
    assert_eq!(placed((1850, 300), (200, 260), PRIMARY), (1650, 300));
    assert_eq!(placed((400, 950), (200, 260), PRIMARY), (400, 690));
    assert_eq!(placed((1900, 1060), (200, 260), PRIMARY), (1700, 800));
}

#[test]
fn stays_on_a_second_screen_with_negative_coordinates() {
    let left = Area { x: -1440, y: -200, width: 1440, height: 900 };
    assert_eq!(placed((-1200, 100), (200, 300), left), (-1200, 100));
    assert_eq!(placed((-50, 620), (200, 300), left), (-250, 320));
    assert_eq!(placed((-1430, 100), (200, 800), left), (-1430, -100));
}

#[test]
fn holds_within_the_screen_when_neither_side_of_the_pointer_fits() {
    let small = Area { x: 100, y: 50, width: 500, height: 400 };
    assert_eq!(placed((300, 220), (350, 300), small), (250, 150));
}

#[test]
fn shows_the_start_of_a_menu_larger_than_the_screen_without_overflowing() {
    let tiny = Area { x: 20, y: -30, width: 180, height: 120 };
    assert_eq!(placed((80, 10), (400, 600), tiny), (20, -30));
    let extreme = Area { x: i32::MAX - 10, y: i32::MIN + 10, width: u32::MAX, height: 0 };
    let (x, y) = placed((i32::MAX, i32::MIN), (u32::MAX, u32::MAX), extreme);
    assert_eq!(x, i32::MAX - 10);
    assert_eq!(y, i32::MIN + 10);
}

#[test]
fn turns_plain_and_ticked_entries_into_menu_lines() {
    let plain = [Entry::item("details", "Details"), Entry::Rule, Entry::item("print", "Print")];
    let (lines, has_ticks) = prepared(&plain);
    assert!(!has_ticks);
    assert_eq!(lines.len(), 3);
    assert_eq!(lines[0].id.as_str(), "details");
    assert_eq!(lines[0].text.as_str(), "Details");
    assert!(!lines[0].rule && !lines[0].ticked);
    assert!(lines[1].rule);
    assert_eq!(lines[2].id.as_str(), "print");

    let ticked = [Entry::tick("label:a", "Work", true), Entry::tick("label:b", "Travel", false)];
    let (lines, has_ticks) = prepared(&ticked);
    assert!(has_ticks);
    assert_eq!(lines.len(), 2);
    assert!(lines[0].ticked);
    assert!(!lines[1].ticked);
}

#[test]
fn drops_stray_or_doubled_rules_and_an_empty_menu() {
    let messy = [
        Entry::Rule,
        Entry::Rule,
        Entry::item("a", "First"),
        Entry::Rule,
        Entry::Rule,
        Entry::item("b", "Second"),
        Entry::Rule,
    ];
    let (lines, _) = prepared(&messy);
    let kinds: Vec<(&str, bool)> = lines.iter().map(|line| (line.id.as_str(), line.rule)).collect();
    assert_eq!(kinds, [("a", false), ("", true), ("b", false)]);

    assert!(prepared(&[]).0.is_empty());
    assert!(prepared(&[Entry::Rule, Entry::Rule]).0.is_empty());
}
