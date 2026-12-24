use super::*;

fn record(time: u64, level: &str, text: &str) -> Record {
    Record { time, level: level.to_string(), area: "pm_light_core::dns".to_string(), text: text.to_string() }
}

#[test]
fn the_newest_record_is_last() {
    let text = text_of([record(2000, "warn", "second"), record(1000, "info", "first")].iter());
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 2);
    assert!(lines[0].ends_with(" info pm_light_core::dns: first"), "{text}");
    assert!(lines[1].ends_with(" warn pm_light_core::dns: second"), "{text}");
    assert_eq!(text_of([].iter()), "");
}
