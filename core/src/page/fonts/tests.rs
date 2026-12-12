use super::*;
use parley::fontique::{Collection, CollectionOptions, SourceCache};

fn system() -> FontContext {
    FontContext {
        source_cache: SourceCache::new_shared(),
        collection: Collection::new(CollectionOptions { shared: true, system_fonts: true }),
    }
}

/// The ascent and descent of a family's first font.
fn heights(context: &mut FontContext, name: &str) -> (i16, i16) {
    let family = context.collection.family_by_name(name).expect("a font of macOS");
    let file = family.fonts().first().and_then(|font| font.load(None)).expect("its file");
    let table = tables(file.as_ref()).expect("a font")[0];
    let at = |by: usize| i16::from_be_bytes(number(file.as_ref(), table + by).expect("two bytes"));
    (at(4), at(6))
}

#[test]
fn the_three_get_their_room_and_stand_for_the_generic_families() {
    let (mut before, mut after) = (system(), system());
    give_room(&mut after);
    for (generic, name) in ROOMIER {
        let ((ascent, descent), (raised, kept)) = (heights(&mut before, name), heights(&mut after, name));
        assert_eq!(descent, kept, "{name}");
        let more = f32::from(raised - ascent) / f32::from(ascent - descent);
        assert!((more - 0.15).abs() < 0.001, "{name}: {more}");
        let wanted = after.collection.family_id(name);
        assert_eq!(after.collection.generic_families(generic).next(), wanted, "{name}");
    }
}

#[test]
fn every_weight_of_a_family_is_still_there() {
    let (mut before, mut after) = (system(), system());
    give_room(&mut after);
    for (_, name) in ROOMIER {
        let count =
            |context: &mut FontContext| context.collection.family_by_name(name).expect("a family").fonts().len();
        assert_eq!(count(&mut before), count(&mut after), "{name}");
    }
}

#[test]
fn a_file_that_is_no_font_is_left_alone() {
    for file in [&b""[..], b"ttcf", b"ttcf\0\0\0\0\xff\xff\xff\xff", b"\0\x01\0\0\0\x01\0\0\0\0\0\0hhea", &[0xff; 64]] {
        assert_eq!(with_room(file), None);
    }
}
