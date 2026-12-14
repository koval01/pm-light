use super::*;

#[test]
fn web_and_mail_addresses_may_leave_the_app() {
    for link in ["https://proton.me/", "http://example.com/a?b=c", "mailto:a@example.com", "HTTPS://proton.me/"] {
        assert!(openable(link).is_some(), "{link}");
    }
}

#[test]
fn nothing_that_could_run_something_leaves_the_app() {
    for link in [
        "file:///etc/passwd",
        "smb://evil.example/share",
        "javascript:alert(1)",
        "x-apple.systempreferences:com.apple.preference",
        "ms-msdt:/id",
        "",
        "not a url",
    ] {
        assert!(openable(link).is_none(), "{link}");
    }
}

#[test]
fn office_files_with_macros_are_known_by_name() {
    assert!(may_hold_macros("budget.XLSM") && may_hold_macros("letter.docm"));
    assert!(!may_hold_macros("budget.xlsx") && !may_hold_macros("letter.docx") && !may_hold_macros("docm"));
}

#[test]
fn only_safe_types_are_shown() {
    assert!(can_preview("IMAGE/PNG") && can_preview("text/plain"));
    assert!(!can_preview("text/html") && !can_preview("application/pdf") && !can_preview(""));
}

pub const PNG_1X1: &[u8] = &[
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 0x0d, 0x49, 0x48, 0x44, 0x52, 0, 0, 0, 1, 0, 0, 0, 1, 8,
    6, 0, 0, 0,
];

fn png_header(width: u32, height: u32) -> Vec<u8> {
    let mut data = PNG_1X1.to_vec();
    data[16..20].copy_from_slice(&width.to_be_bytes());
    data[20..24].copy_from_slice(&height.to_be_bytes());
    data
}

const WINDOWS_PROGRAM: &[u8] = b"MZ\x90\x00\x03\x00\x00\x00";
const MAC_PROGRAM: &[u8] = &[0xcf, 0xfa, 0xed, 0xfe, 0x0c, 0, 0, 1];

#[test]
fn ordinary_documents_raise_nothing() {
    assert_eq!(assess("report.pdf", b"%PDF-1.7"), None);
    assert_eq!(assess("notes", b"hello"), None);
}

#[test]
fn what_runs_on_opening_is_flagged_in_any_case() {
    for name in ["a.WEBLOC", "a.mobileconfig", "a.docm", "a.html", "a.terminal", "a.desktop", "a.py"] {
        assert_eq!(assess(name, b"hello"), Some(FileRisk::Runnable), "{name}");
    }
}

/// What phishing has carried since the first list: a remote desktop file opens a session to the sender's machine, an
/// Excel add-in or a `OneNote` page runs code, `ClickOnce` installs a program, a search connector reaches a share.
#[test]
fn what_mail_has_carried_lately_is_flagged() {
    for name in [
        "connect.rdp",
        "report.xll",
        "notes.one",
        "setup.appref-ms",
        "app.application",
        "folder.searchConnector-ms",
        "data.iqy",
        "sheet.slk",
        "fix.diagcab",
        "update.msu",
        "root.cer",
        "a.theme",
        "a.shortcut",
        "a.saver",
        "a.flatpakref",
        "a.pyw",
    ] {
        assert_eq!(assess(name, b"hello"), Some(FileRisk::Runnable), "{name}");
    }
    // Plain data with a name like these is not.
    for name in ["firmware.bin", "notes.txt", "photo.jpeg", "offer.pdf", "table.csv"] {
        assert_eq!(assess(name, b"hello"), None, "{name}");
    }
}

#[test]
fn a_program_by_name_is_flagged() {
    for name in ["setup.exe", "invoice.pdf.exe", "RUN.BAT", "x.ps1", "a.command", "b.scr"] {
        assert_eq!(assess(name, b"hello"), Some(FileRisk::Runnable), "{name}");
    }
}

#[test]
fn a_program_dressed_as_a_document_is_called_out() {
    assert_eq!(assess("invoice.pdf", WINDOWS_PROGRAM), Some(FileRisk::Disguised));
    assert_eq!(assess("photo.jpg", MAC_PROGRAM), Some(FileRisk::Disguised));
}

#[test]
fn an_honest_program_is_only_runnable() {
    assert_eq!(assess("tool.exe", WINDOWS_PROGRAM), Some(FileRisk::Runnable));
}

#[test]
fn a_real_image_passes() {
    assert!(is_displayable_image("image/png", &png_header(800, 600)));
}

#[test]
fn a_decompression_bomb_is_refused_before_decoding() {
    assert!(!is_displayable_image("image/png", &png_header(100_000, 100_000)));
}

#[test]
fn something_that_only_claims_to_be_an_image_is_refused() {
    assert!(!is_displayable_image("image/png", b"<script>alert(1)</script>"));
}

#[test]
fn an_oversized_image_is_refused_unread() {
    assert!(!is_displayable_image("image/png", &vec![0; MAX_IMAGE_BYTES + 1]));
}

#[test]
fn an_svg_has_its_own_small_limit() {
    assert!(is_displayable_image("image/svg+xml", b"<svg/>"));
    assert!(!is_displayable_image("image/svg+xml", &vec![b' '; MAX_SVG_BYTES + 1]));
}

fn padded_png(length: usize) -> Vec<u8> {
    let mut data = png_header(10, 10);
    data.resize(length, 0);
    data
}

#[test]
fn an_image_at_the_size_limit_passes_and_one_byte_more_does_not() {
    assert!(is_displayable_image("image/png", &padded_png(MAX_IMAGE_BYTES)));
    assert!(!is_displayable_image("image/png", &padded_png(MAX_IMAGE_BYTES + 1)));
}

#[test]
fn the_image_limits_leave_room_for_real_photos_and_drawings() {
    assert!(is_displayable_image("image/png", &padded_png(12 * 1024 * 1024)));
    let drawing = format!("<svg>{}</svg>", " ".repeat(900 * 1024));
    assert!(is_displayable_image("image/svg+xml", drawing.as_bytes()));
}

#[test]
fn a_name_keeps_only_its_last_part() {
    assert_eq!(safe_file_name("../../.ssh/config"), "config");
    assert_eq!(safe_file_name("..\\..\\Windows\\win.ini"), "win.ini");
    assert_eq!(safe_file_name("/etc/passwd"), "passwd");
    assert_eq!(safe_file_name("report.pdf"), "report.pdf");
}

#[test]
fn characters_a_file_system_or_a_shell_reads_are_dropped() {
    assert_eq!(safe_file_name("a:b*c?d\"e<f>g|h.txt"), "abcdefgh.txt");
    assert_eq!(safe_file_name("tab\there\nnew.txt"), "tabherenew.txt");
}

#[test]
fn every_invisible_or_reordering_character_is_dropped() {
    for c in [
        '\u{ad}', '\u{61c}', '\u{180e}', '\u{200b}', '\u{200f}', '\u{2028}', '\u{202e}', '\u{2060}', '\u{2069}',
        '\u{feff}',
    ] {
        assert_eq!(safe_file_name(&format!("invoice{c}fdp.exe")), "invoicefdp.exe", "U+{:04X}", u32::from(c));
    }
}

#[test]
fn ordinary_letters_of_any_script_stay() {
    for name in [
        "\u{41e}\u{442}\u{447}\u{451}\u{442}.pdf",
        "\u{5831}\u{544a}\u{66f8}.pdf",
        "r\u{e9}sum\u{e9}.docx",
        "a-b_c (1).txt",
        "na\u{ef}ve 2.png",
    ] {
        assert_eq!(safe_file_name(name), name);
    }
}

#[test]
fn trailing_dots_and_spaces_cannot_hide_an_extension() {
    assert_eq!(safe_file_name("a.exe ."), "a.exe");
    assert_eq!(safe_file_name("  .hidden  "), "hidden");
    assert_eq!(safe_file_name("a   b.txt"), "a b.txt");
}

#[test]
fn a_name_with_nothing_left_falls_back() {
    for name in ["", "...", "   ", "../", "\u{202e}", "?*:"] {
        assert_eq!(safe_file_name(name), FALLBACK, "{name:?}");
    }
}

#[test]
fn reserved_windows_names_are_prefixed_in_any_case_and_with_any_extension() {
    assert_eq!(safe_file_name("CON"), "_CON");
    assert_eq!(safe_file_name("com1.txt"), "_com1.txt");
    assert_eq!(safe_file_name("Lpt9.tar.gz"), "_Lpt9.tar.gz");
    assert_eq!(safe_file_name("console.txt"), "console.txt");
}

#[test]
fn a_name_at_the_limit_is_left_whole() {
    let name = format!("{}.pdf", "a".repeat(MAX_NAME_CHARS - 4));
    assert_eq!(safe_file_name(&name), name);
}

#[test]
fn a_long_name_loses_its_middle_and_keeps_its_extension() {
    let name = safe_file_name(&format!("{}.exe", "a".repeat(500)));
    assert_eq!(name.chars().count(), MAX_NAME_CHARS);
    assert_eq!(name, format!("{}.exe", "a".repeat(MAX_NAME_CHARS - 4)));
}

#[test]
fn a_long_name_counts_characters_not_bytes() {
    let name = safe_file_name(&format!("{}.pdf", "\u{436}".repeat(300)));
    assert_eq!(name.chars().count(), MAX_NAME_CHARS);
    assert!(std::path::Path::new(&name).extension().is_some_and(|end| end == "pdf"));
}

#[test]
fn a_long_name_without_an_extension_is_cut() {
    let name = safe_file_name(&"b".repeat(500));
    assert_eq!(name, "b".repeat(MAX_NAME_CHARS));
}

#[test]
fn an_overlong_extension_is_not_kept_at_the_cost_of_the_name() {
    let extension = "x".repeat(MAX_EXTENSION_CHARS + 1);
    let name = safe_file_name(&format!("{}.{extension}", "c".repeat(300)));
    assert_eq!(name, "c".repeat(MAX_NAME_CHARS));
}

#[test]
fn the_longest_extension_kept_is_kept_whole() {
    let extension = "y".repeat(MAX_EXTENSION_CHARS);
    let name = safe_file_name(&format!("{}.{extension}", "d".repeat(300)));
    assert_eq!(name.chars().count(), MAX_NAME_CHARS);
    assert!(name.ends_with(&format!(".{extension}")));
}

#[test]
fn a_shortened_stem_does_not_end_in_a_space_before_the_extension() {
    let stem = format!("{} {}", "e".repeat(MAX_NAME_CHARS - 5), "f".repeat(100));
    let name = safe_file_name(&format!("{stem}.exe"));
    assert_eq!(name, format!("{}.exe", "e".repeat(MAX_NAME_CHARS - 5)));
}

#[test]
fn a_shown_line_keeps_ordinary_text_as_it_is() {
    assert_eq!(shown_line("Ann Example", 80), "Ann Example");
    assert_eq!(
        shown_line("Zo\u{eb} M\u{fc}ller \u{2014} \u{ab}Ltd\u{bb}", 80),
        "Zo\u{eb} M\u{fc}ller \u{2014} \u{ab}Ltd\u{bb}"
    );
}

#[test]
fn a_shown_line_has_no_breaks_controls_or_reordering() {
    assert_eq!(shown_line("Ann\nExample\r\n\tLtd", 80), "Ann Example Ltd");
    assert_eq!(shown_line("Ann\u{202e}cod.exe", 80), "Anncod.exe");
    assert_eq!(shown_line("A\u{200b}n\u{feff}n\u{2066}", 80), "Ann");
    assert_eq!(shown_line("  \u{0}  ", 80), "");
}

#[test]
fn a_shown_line_ends_with_an_ellipsis_at_its_limit() {
    assert_eq!(shown_line("abcdef", 6), "abcdef");
    assert_eq!(shown_line("abcdefg", 6), "abcde\u{2026}");
    assert_eq!(shown_line("abcd efg", 6), "abcd\u{2026}");
    assert_eq!(shown_line(&"\u{e9}".repeat(500), 10).chars().count(), 10);
}

/// A name cut to length must not end on a dot or a space: Windows drops them, and the part before becomes the
/// extension. `<195 letters>.bat.<20 letters>` was cut to `<195 letters>.bat.`, judged to have no extension, and saved
/// with no warning as a batch file.
#[test]
fn a_cut_never_leaves_an_end_that_windows_drops() {
    let name = safe_file_name(&format!("{}.bat.{}", "a".repeat(195), "b".repeat(MAX_EXTENSION_CHARS + 4)));
    assert_eq!(name, format!("{}.bat", "a".repeat(195)));
    assert_eq!(assess(&name, b"echo"), Some(FileRisk::Runnable));
    for length in 150..260 {
        for tail in [".", " ", ". ", " .", ".exe.", "x. . ."] {
            let before = format!("{}{tail}", "a".repeat(length));
            for name in [format!("{before}{}", "z".repeat(40)), format!("{before}.{}", "z".repeat(40))] {
                let saved = safe_file_name(&name);
                assert!(!saved.ends_with(['.', ' ']), "{name:?} became {saved:?}");
                assert!(saved.chars().count() <= MAX_NAME_CHARS, "{saved:?}");
            }
        }
    }
}

#[test]
fn the_extension_is_read_past_what_windows_drops() {
    for name in ["a.bat.", "a.bat ", "a.bat. .", "a.EXE..."] {
        assert!(is_runnable(name), "{name:?}");
        assert_eq!(assess(name, b"text"), Some(FileRisk::Runnable), "{name:?}");
    }
    assert!(may_hold_macros("a.docm."));
    assert!(!is_runnable("..."), "only dots");
    assert!(!is_runnable("bat."), "a name with no extension");
}

#[test]
fn every_device_name_windows_reserves_is_prefixed() {
    for name in [
        "COM0.txt",
        "lpt0",
        "com\u{b9}",
        "COM\u{b2}.log",
        "lpt\u{b3}.txt",
        "CONIN$",
        "conout$.txt",
        "con .txt",
        "nul   .tar.gz",
        "Aux",
    ] {
        let saved = safe_file_name(name);
        assert!(saved.starts_with('_'), "{name:?} became {saved:?}");
    }
    for name in ["com10.txt", "lpt\u{b4}", "conin", "con$", "nullify.txt", "com.txt"] {
        assert_eq!(safe_file_name(name), name, "{name:?}");
    }
}
