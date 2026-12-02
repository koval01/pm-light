use super::*;

#[test]
fn an_image_carried_in_the_mail_is_written_back_as_it_was() {
    assert_eq!(
        clean_css(r#"background:url("data:image/png;base64,AA")"#),
        r#"background:url("data:image/png;base64,AA")"#
    );
    assert_eq!(
        clean_css("background:url('data:image/gif;base64,R0')"),
        r#"background:url("data:image/gif;base64,R0")"#
    );
}

#[test]
fn a_quoted_address_becomes_none_in_place() {
    for css in [r#"background:url("https://a.io/p")"#, "background:url('//a.io/p')", r#"background:url("x.png")"#] {
        assert_eq!(clean_css(css), "background:none", "{css}");
    }
}

#[test]
fn a_reference_inside_the_mail_stays() {
    assert_eq!(clean_css("filter:url(#blur)"), "filter:url(#blur)");
    assert_eq!(clean_css(r##"filter:url("#blur")"##), r##"filter:url("#blur")"##);
}

#[test]
fn quotes_cannot_break_out_of_a_written_url() {
    let clean = clean_css(r#"background:url("data:image/png,a\"b\\c")"#);
    assert_eq!(clean, r#"background:url("data:image/png,abc")"#);
}

#[test]
fn the_rule_after_a_blocked_import_survives() {
    assert_eq!(clean_css("@import 'https://a.io/x.css';p{color:red}"), "p{color:red}");
    assert_eq!(clean_css("@charset \"utf-8\";p{color:red}"), "p{color:red}");
}

#[test]
fn the_rule_after_a_blocked_block_survives() {
    assert_eq!(clean_css("@font-face{font-family:x;src:url(https://a.io/f)}p{color:red}"), "p{color:red}");
    assert_eq!(clean_css("@-moz-document url-prefix(){p{color:blue}}a{color:red}"), "a{color:red}");
}

#[test]
fn a_comment_leaves_a_space_and_nothing_of_itself() {
    assert_eq!(clean_css("a/**/b"), "a b");
    assert_eq!(clean_css("p{color:/* hidden */red}"), "p{color: red}");
}

#[test]
fn a_shadow_s_count_ends_with_its_declaration() {
    let css = "p{box-shadow:0 0 1px red;font-family:A,B,C,D,E,F}";
    assert_eq!(clean_css(css), css);
}

#[test]
fn commas_outside_shadows_are_never_counted() {
    for css in [
        "font-family:A,B,C,D,E,F,G",
        "a,b,c,d,e,f{color:red}",
        "p{transition:color 1s,margin 1s,padding 1s,border 1s,width 1s,height 1s}",
    ] {
        assert_eq!(clean_css(css), css);
    }
}

#[test]
fn ordinary_strings_stay_at_any_depth() {
    for css in [r#"font-family:"Helvetica Neue""#, r#"p{font-family:"Helvetica Neue"}"#, r#"q{quotes:"«" "»"}"#] {
        assert_eq!(clean_css(css), css);
    }
}

#[test]
fn an_address_in_a_string_is_emptied_where_a_function_could_fetch_it() {
    assert_eq!(clean_css(r#"p{background:image-set("https://a.io/p" 1x)}"#), r#"p{background:image-set("" 1x)}"#);
    assert_eq!(clean_css(r#"p{content:"https://a.io/p"}"#), r#"p{content:""}"#);
}

#[test]
fn a_string_outside_every_block_and_function_is_only_text() {
    // Only a function or a rule's block can turn a string into a request.
    let css = r#"content:"https://a.io/p""#;
    assert_eq!(clean_css(css), css);
}

#[test]
fn attribute_selectors_keep_their_brackets() {
    let css = r#"a[title="x"]{color:red}"#;
    assert_eq!(clean_css(css), css);
}

#[test]
fn nesting_past_the_limit_is_dropped_and_up_to_it_kept() {
    let deep = |levels: usize| format!("{}x{}", "(".repeat(levels), ")".repeat(levels));
    assert_eq!(clean_css(&deep(MAX_CSS_DEPTH)), deep(MAX_CSS_DEPTH));
    let past = clean_css(&deep(MAX_CSS_DEPTH + 1));
    assert!(!past.contains('x'), "{past}");
    assert_eq!(past, format!("{}{}", "(".repeat(MAX_CSS_DEPTH + 1), ")".repeat(MAX_CSS_DEPTH + 1)));
}

#[test]
fn fixed_is_changed_only_as_a_position() {
    assert_eq!(clean_css("p{position:fixed}"), "p{position:static}");
    assert_eq!(clean_css("p{position:sticky}"), "p{position:static}");
    for css in ["p{background-attachment:fixed}", "p{table-layout:fixed}", "p{position:relative}"] {
        assert_eq!(clean_css(css), css);
    }
}

#[test]
fn blocked_properties_are_renamed_and_their_value_cannot_fetch() {
    assert_eq!(clean_css("p{behavior:url(x.htc)}"), "p{x-removed:none}");
    assert_eq!(clean_css("p{-MOZ-binding:url(x.xml)}"), "p{x-removed:none}");
}

#[test]
fn every_kind_of_shadow_is_held_to_four_layers() {
    for property in ["box-shadow", "TEXT-SHADOW", "-webkit-box-shadow", "-moz-box-shadow"] {
        let layers = ["0 0 1px red"; 6].join(",");
        let clean = clean_css(&format!("p{{{property}:{layers}}}"));
        assert_eq!(clean.matches("red").count(), MAX_SHADOW_LAYERS, "{clean}");
    }
}

#[test]
fn a_shadow_ends_at_its_semicolon_and_later_commas_are_not_its_layers() {
    let css = "p{box-shadow:0 0 red;x,x,x,x,x,x,x}";
    assert_eq!(clean_css(css), css);
}
