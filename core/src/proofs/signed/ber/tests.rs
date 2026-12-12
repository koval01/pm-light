use super::{Broken, to_der, to_der_padded};

#[test]
fn der_comes_out_as_it_went_in() {
    let der = [0x30, 0x06, 0x02, 0x01, 0x05, 0x04, 0x01, 0xaa];
    assert_eq!(to_der(&der), Ok(der.to_vec()));
    let signature = include_bytes!("../fixtures/rsa-sha256.p7s");
    assert_eq!(to_der(signature).as_deref(), Ok(&signature[..]));
}

#[test]
fn an_open_length_is_closed() {
    let ber = [0x30, 0x80, 0x02, 0x01, 0x05, 0x00, 0x00];
    assert_eq!(to_der(&ber), Ok(vec![0x30, 0x03, 0x02, 0x01, 0x05]));
}

#[test]
fn open_lengths_inside_each_other_are_closed() {
    let ber = [0x30, 0x80, 0xa0, 0x80, 0x02, 0x01, 0x07, 0x00, 0x00, 0x00, 0x00];
    assert_eq!(to_der(&ber), Ok(vec![0x30, 0x05, 0xa0, 0x03, 0x02, 0x01, 0x07]));
}

#[test]
fn an_octet_string_in_pieces_is_joined() {
    let ber = [0x24, 0x80, 0x04, 0x02, 0x61, 0x62, 0x04, 0x01, 0x63, 0x00, 0x00];
    assert_eq!(to_der(&ber), Ok(vec![0x04, 0x03, 0x61, 0x62, 0x63]));
    let pieces_of_known_length = [0x24, 0x07, 0x04, 0x02, 0x61, 0x62, 0x04, 0x01, 0x63];
    assert_eq!(to_der(&pieces_of_known_length), Ok(vec![0x04, 0x03, 0x61, 0x62, 0x63]));
}

#[test]
fn a_piece_that_is_no_octet_string_is_refused() {
    let ber = [0x24, 0x80, 0x02, 0x01, 0x05, 0x00, 0x00];
    assert_eq!(to_der(&ber), Err(Broken::Length));
}

#[test]
fn a_long_length_that_could_be_short_is_made_short() {
    assert_eq!(to_der(&[0x04, 0x81, 0x01, 0xaa]), Ok(vec![0x04, 0x01, 0xaa]));
    assert_eq!(to_der(&[0x04, 0x82, 0x00, 0x01, 0xaa]), Ok(vec![0x04, 0x01, 0xaa]));
}

#[test]
fn long_content_gets_a_long_length() {
    let mut ber = vec![0x04, 0x80 | 2, 0x01, 0x00];
    ber.extend(std::iter::repeat_n(0x61, 256));
    let der = to_der(&ber).unwrap();
    assert_eq!(der.get(..4), Some(&[0x04, 0x82, 0x01, 0x00][..]));
    assert_eq!(der.len(), 260);
    let mut short = vec![0x04, 0x81, 0x80];
    short.extend(std::iter::repeat_n(0x61, 128));
    assert_eq!(to_der(&short).unwrap().get(..3), Some(&[0x04, 0x81, 0x80][..]));
}

#[test]
fn a_high_tag_number_is_kept_whole() {
    let ber = [0xbf, 0x81, 0x01, 0x80, 0x05, 0x00, 0x00, 0x00];
    assert_eq!(to_der(&ber), Ok(vec![0xbf, 0x81, 0x01, 0x02, 0x05, 0x00]));
}

#[test]
fn the_signature_openssl_streams_is_read() {
    let streamed = include_bytes!("../fixtures/rsa-streamed.p7m");
    assert_eq!(streamed.get(1), Some(&0x80));
    let der = to_der(streamed).unwrap();
    assert_eq!(der.get(1), Some(&0x82));
    assert_eq!(to_der(&der), Ok(der.clone()));
}

#[test]
fn what_ends_too_soon_is_refused() {
    for broken in [&[][..], &[0x30], &[0x30, 0x05, 0x02], &[0x30, 0x80, 0x02, 0x01, 0x05], &[0x04, 0x82, 0x01], &[0x1f]]
    {
        assert_eq!(to_der(broken), Err(Broken::Short), "{broken:02x?}");
    }
    assert_eq!(to_der(&[0x30, 0x80, 0x02, 0x01, 0x05, 0x00]), Err(Broken::Short));
}

#[test]
fn a_child_longer_than_its_parent_is_refused() {
    assert_eq!(to_der(&[0x30, 0x02, 0x04, 0x02, 0x61, 0x62]), Err(Broken::Short));
}

#[test]
fn impossible_lengths_are_refused() {
    assert_eq!(to_der(&[0x04, 0x80, 0x00, 0x00]), Err(Broken::Length));
    assert_eq!(to_der(&[0x04, 0x85, 1, 0, 0, 0, 0]), Err(Broken::Length));
    assert_eq!(to_der(&[0x04, 0xff]), Err(Broken::Length));
    assert_eq!(to_der(&[0x1f, 0x81, 0x81, 0x81, 0x81, 0x81, 0x01, 0x00]), Err(Broken::Length));
    // Four bytes of length, far more than there is.
    assert_eq!(to_der(&[0x04, 0x84, 0xff, 0xff, 0xff, 0xff, 0x00]), Err(Broken::Short));
}

#[test]
fn bytes_after_the_value_are_refused() {
    assert_eq!(to_der(&[0x05, 0x00, 0x00]), Err(Broken::Trailing));
}

#[test]
fn nesting_past_the_limit_is_refused_without_running_out_of_stack() {
    let deep = |levels: usize| {
        let mut ber = vec![];
        for _ in 0..levels {
            ber.extend([0x30, 0x80]);
        }
        ber.extend([0x05, 0x00]);
        for _ in 0..levels {
            ber.extend([0x00, 0x00]);
        }
        ber
    };
    assert!(to_der(&deep(48)).is_ok());
    assert_eq!(to_der(&deep(49)), Err(Broken::Deep));
    assert_eq!(to_der(&deep(100_000)), Err(Broken::Deep));
}

#[test]
fn zeros_after_the_value_are_room_left_over_and_anything_else_is_refused() {
    assert_eq!(to_der_padded(&[0x04, 0x01, 0xaa, 0, 0, 0]), Ok(vec![0x04, 0x01, 0xaa]));
    assert_eq!(to_der_padded(&[0x04, 0x01, 0xaa]), Ok(vec![0x04, 0x01, 0xaa]));
    assert_eq!(to_der_padded(&[0x04, 0x01, 0xaa, 0, 1]), Err(Broken::Trailing));
    assert_eq!(to_der_padded(&[0x04, 0x02, 0xaa]), Err(Broken::Short));
    assert_eq!(to_der_padded(&[]), Err(Broken::Short));
}
