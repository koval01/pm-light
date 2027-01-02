use super::*;

#[test]
fn every_way_to_write_an_address_has_one_name() {
    for written in ["someone@proton.me", "Some.One@Proton.me", "some-one+shop@proton.me", "s_o.m-e.one+a+b.c@PROTON.ME"]
    {
        assert_eq!(of_address(written), "someone@proton.me", "{written}");
    }
}

#[test]
fn the_domain_keeps_its_dots_and_lines() {
    assert_eq!(of_address("a.b@my-own_site.example.org"), "ab@my-own_site.example.org");
    assert_eq!(of_address("\"a@b\"@example.org"), "\"a@b\"@example.org");
}

#[test]
fn a_domain_stands_by_itself() {
    assert_eq!(of_domain("Some.One+x@My-Site.example"), "@my-site.example");
    assert_eq!(of_domain("\"a@b\"@example.org"), "@example.org");
}

#[test]
fn what_is_no_address_still_has_a_name() {
    assert_eq!((of_address(""), of_domain("")), ("@".into(), "@".into()));
    assert_eq!(of_address("+@"), "@");
}
