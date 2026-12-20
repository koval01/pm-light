use super::sets_colours;
use crate::html::protect;

/// As the reader gets it: cleaned first.
fn coloured(mail: &str) -> bool {
    sets_colours(&protect(mail).html)
}

#[test]
fn a_letter_without_colours_has_none() {
    for mail in [
        "",
        "words",
        r#"<div dir="ltr">Hello,<div><br></div><div>the plan stands.</div></div>"#,
        r#"<div style="font-family: Arial, sans-serif; font-size: 14px;">Hello</div>"#,
        r#"<div style='font-family:"Segoe UI",Arial;font-size:14px'>Hello</div>"#,
        r#"<p style="margin:0 0 1em;line-height:1.5 !important;text-align:left;">a</p>"#,
        r#"<p style="FONT: italic 12px/30px Georgia, serif">a</p>"#,
        r#"<table border="1" style="border-collapse:collapse"><tr><td style="border:1px solid">a</td></tr></table>"#,
        r#"<blockquote style="border:none;border-left:2px solid;padding-left:1ex">a</blockquote>"#,
        r#"<a href="https://example.com" style="text-decoration:none">a</a>"#,
        "<style>p, div.a > #b { margin: 0 } .c{font-size:12px;;}</style><p>a</p>",
        r#"<img src="data:image/png;base64,AAAA" width="10"><font size="2" face="Arial">a</font>"#,
    ] {
        assert!(!coloured(mail), "{mail}");
    }
}

#[test]
fn every_way_to_set_a_colour_is_found() {
    for mail in [
        r#"<font color="black">a</font>"#,
        r##"<table bgcolor="#ffffff"><tr><td>a</td></tr></table>"##,
        "<mark>a</mark>",
        r#"<p style="color:black">a</p>"#,
        r#"<p style="COLOR:#000">a</p>"#,
        r#"<p style="c\6f lor:#000">a</p>"#,
        r#"<p style="font-size:12px;color:rgb(0,0,0)">a</p>"#,
        r#"<p style="font-size:12px&#59;color:black">a</p>"#,
        r#"<p style="&#99;olor:black">a</p>"#,
        r#"<p style="background:white">a</p>"#,
        r#"<p style="background-image:url(data:image/png;base64,AAAA)">a</p>"#,
        r#"<p style="border:1px solid black">a</p>"#,
        r#"<p style="border-left:1px #ccc solid">a</p>"#,
        r#"<p style="text-decoration:underline red">a</p>"#,
        r#"<p style="opacity:0">a</p>"#,
        r#"<p style="filter:invert(1)">a</p>"#,
        r#"<p style="box-shadow:0 0 1px">a</p>"#,
        r#"<p style="-webkit-text-fill-color:black">a</p>"#,
        "<style>p{color:black}</style><p>a</p>",
        "<style>p{margin:0}</style><style>p{margin:0;background:#fff}</style><p>a</p>",
        "<style>@media screen{p{color:black}}</style><p>a</p>",
        "<p>a</p><div><div><span style='color:#000'>deep</span></div></div>",
    ] {
        assert!(coloured(mail), "{mail}");
    }
}

/// In doubt the mail stays as it was made.
#[test]
fn what_cannot_be_read_counts_as_a_colour() {
    for mail in [
        r#"<p style="some-new-property:1">a</p>"#,
        r#"<p style="--ink:1px">a</p>"#,
        r#"<p style="width:calc(1px + 1px)">a</p>"#,
        r#"<p style="width:var(--a)">a</p>"#,
        r#"<p style="width #000">a</p>"#,
        r#"<p style="font-size:12px}color:black">a</p>"#,
        r#"<p style="border:1px solid currentcolor">a</p>"#,
        "<style>p{margin:0;a{margin:0}}</style><p>a</p>",
        "<style>@page{margin:0}</style><p>a</p>",
    ] {
        assert!(coloured(mail), "{mail}");
    }
}
