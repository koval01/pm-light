//! What a page's pictures hold in memory.

use super::*;
use base64::Engine as _;
use std::fmt::Write as _;

const SIDE: u32 = 1000;
/// The width and height the pictures are drawn at.
const DRAWN: u32 = 100;
const PLACE: Sight = Sight { width: 400, height: 300, scale: 1.0 };

fn file(red: u8) -> Vec<u8> {
    let mut file = std::io::Cursor::new(Vec::new());
    let picture = image::RgbImage::from_pixel(SIDE, SIDE, image::Rgb([red, 0, 0]));
    image::DynamicImage::ImageRgb8(picture).write_to(&mut file, image::ImageFormat::Png).expect("a picture");
    file.into_inner()
}

fn address(file: &[u8]) -> String {
    format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(file))
}

/// Ten pictures, one under the other, 300 pixels from each to the next.
fn album() -> Page {
    let html = (0..10).fold(String::from("<body style='margin:0'>"), |mut html, at| {
        let _ = write!(
            html,
            "<div style='height:300px'><img width={DRAWN} height={DRAWN} style='display:block' src='{}'></div>",
            address(&file(200 + at))
        );
        html
    });
    Page::open(&html, &fonts(), PLACE).expect("within the limits")
}

const fn bytes(pictures: usize) -> usize {
    pictures * (DRAWN as usize) * (DRAWN as usize) * 4
}

#[test]
fn a_page_holds_only_the_pictures_of_the_band_at_the_size_they_are_drawn() {
    let mut page = album();
    assert_eq!(page.pictures(), (10, 0));
    assert_eq!(page.picture_bytes(), 0, "points made before anything is drawn");
    assert_eq!(page.height(), 3000, "the pictures' sizes are known without their points");

    let band = page.paint(0, 600);
    assert_eq!(pixel(&band, PLACE.width, 50, 50)[0], 200);
    assert_eq!(pixel(&band, PLACE.width, 50, 350)[0], 201);
    assert_eq!(page.picture_bytes(), bytes(2));

    let band = page.paint(1500, 900);
    assert_eq!(pixel(&band, PLACE.width, 50, 50)[0], 205);
    assert_eq!(page.picture_bytes(), bytes(3), "the pictures left above stayed");

    // Back at the top they are there again.
    assert_eq!(pixel(&page.paint(0, 300), PLACE.width, 50, 50)[0], 200);
    assert_eq!(page.picture_bytes(), bytes(1));
}

#[test]
fn pictures_behind_text_are_held_the_same_way() {
    let html = format!(
        "<body style='margin:0'><div style='height:900px'></div><div style=\"height:100px;width:100px;background:url('{}') 0 0/100px 100px no-repeat\"></div><div style='height:900px'></div>",
        address(&file(220))
    );
    let mut page = Page::open(&html, &fonts(), PLACE).expect("within the limits");
    let _ = page.paint(0, 600);
    assert_eq!(page.picture_bytes(), 0, "a picture out of sight was made");
    assert_eq!(pixel(&page.paint(900, 300), PLACE.width, 50, 50)[0], 220);
    assert_eq!(page.picture_bytes(), bytes(1));
}

#[test]
fn a_picture_broken_past_its_start_leaves_its_place_empty() {
    let mut broken = file(200);
    broken.truncate(60);
    let html = format!("<body style='margin:0'><img width=100 height=100 src='{}'><p>after", address(&broken));
    let mut page = Page::open(&html, &fonts(), PLACE).expect("within the limits");
    assert_eq!(pixel(&page.paint(0, 300), PLACE.width, 50, 50), [255, 255, 255, 255]);
    assert_eq!(page.picture_bytes(), 0);
}

#[test]
fn a_picture_drawn_at_many_sizes_is_taken_out_of_its_file_a_few_times_only() {
    let address = address(&file(210));
    let html = (0..200).fold(
        format!("<body style='margin:0'><style>i{{display:block;float:left;width:20px;height:20px;background-image:url('{address}')}}</style>"),
        |mut html, more| {
            let _ = write!(html, "<i style='background-size:{}px'></i>", 20 + more);
            html
        },
    );
    let mut page = Page::open(&html, &fonts(), PLACE).expect("within the limits");
    let band = page.paint(0, 300);
    // The first four sizes are made, and the rest are drawn from them.
    let made: usize = (20..24).map(|side| side * side * 4).sum();
    assert_eq!(page.picture_bytes(), made);
    assert_eq!(pixel(&band, PLACE.width, 10, 10)[0], 210);
    assert_eq!(pixel(&band, PLACE.width, 390, 190)[0], 210, "a place after the first four stayed empty");
    let _ = page.paint(0, 300);
    assert_eq!(page.picture_bytes(), made, "another paint made other sizes");
}

#[test]
fn fonts_at_rest_hold_nothing_made_for_pages() {
    let fonts = fonts();
    assert!(fonts.ready.borrow().is_none(), "made before any page asked");
    let height = |fonts: &Fonts| Page::open("<p>a line", fonts, PLACE).expect("within the limits").height();
    let before = height(&fonts);
    assert!(fonts.ready.borrow().is_some(), "made anew for every page");
    fonts.rest();
    assert!(fonts.ready.borrow().is_none());
    assert_eq!(height(&fonts), before, "a page after a rest is laid out with other fonts");
}
