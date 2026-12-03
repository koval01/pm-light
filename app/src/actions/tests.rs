use super::*;

#[test]
fn a_name_turned_into_a_program_in_the_save_panel_is_looked_at_again() {
    assert!(needs_second_look("notes.txt", "notes.command", b"hello"));
    assert!(needs_second_look("table.xlsx", "table.xlsm", b"hello"));
    assert!(needs_second_look("page.pdf", "page.html", b"hello"));
}

#[test]
fn a_name_kept_or_made_harmless_is_not_asked_about_twice() {
    // The same warning was already given and taken.
    assert!(!needs_second_look("setup.exe", "setup.exe", b"hello"));
    assert!(!needs_second_look("setup.exe", "installer.exe", b"hello"));
    assert!(!needs_second_look("notes.txt", "notes copy.txt", b"hello"));
    assert!(!needs_second_look("setup.exe", "setup.txt", b"hello"));
}

#[test]
fn a_program_inside_any_name_is_known_by_its_bytes() {
    let program = b"MZ\x90\x00\x03\x00\x00\x00\x04\x00\x00\x00\xff\xff\x00\x00";
    assert_eq!(concern("report.pdf", program), Some(Concern::Risk(safety::FileRisk::Disguised)));
    assert_eq!(concern("report.exe", program), Some(Concern::Risk(safety::FileRisk::Runnable)));
    // Renamed from a disguise into an honest name, it is a different warning, so it is shown.
    assert!(needs_second_look("report.pdf", "report.exe", program));
    assert_eq!(concern("slides.ppam", b"hello"), Some(Concern::Macros));
    assert_eq!(concern("letter.docx", b"hello"), None);
}
