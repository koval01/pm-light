//! Pictures inside a letter.
//!
//! While it is written they sit in its text as `data:` addresses, which many mail programs
//! refuse to show, so on sending each becomes a file of the letter that the text points at by `cid:`.

use base64::{Engine, engine::general_purpose::STANDARD};
use lol_html::{RewriteStrSettings, element, rewrite_str};
use std::cell::RefCell;

pub struct Picture {
    pub content_id: String,
    pub name: String,
    pub mime: String,
    pub data: Vec<u8>,
}

/// A name nothing else in any letter has, and that says nothing of who wrote it or with what.
fn new_content_id() -> String {
    let mut id = [0u8; 16];
    rand::fill(&mut id);
    format!("{}@picture", crate::hex(&id))
}

/// The kind and the bytes of a picture written out in an address. Anything else stays in the text as it is.
fn read(src: &str) -> Option<(String, Vec<u8>)> {
    let (head, data) = src.split_once(',')?;
    let mime = head.get(..5).filter(|start| start.eq_ignore_ascii_case("data:")).and_then(|_| head.get(5..))?;
    let mime = mime.strip_suffix(";base64")?.to_ascii_lowercase();
    if !crate::service::is_inline_image(&mime) {
        return None;
    }
    let data: String = data.chars().filter(|c| !c.is_ascii_whitespace()).collect();
    STANDARD.decode(data).ok().filter(|data| !data.is_empty()).map(|data| (mime, data))
}

/// The text with `cid:` addresses, and the pictures they name. The same picture twice is one file.
#[must_use]
pub fn take_out(html: &str) -> (String, Vec<Picture>) {
    let pictures: RefCell<Vec<Picture>> = RefCell::default();
    let rewritten = rewrite_str(
        html,
        RewriteStrSettings {
            element_content_handlers: vec![element!("img[src]", |el| {
                let Some((mime, data)) = el.get_attribute("src").and_then(|src| read(&src)) else { return Ok(()) };
                let mut pictures = pictures.borrow_mut();
                let known = pictures.iter().find(|one| one.data == data && one.mime == mime);
                let content_id = known.map_or_else(new_content_id, |one| one.content_id.clone());
                el.set_attribute("src", &format!("cid:{content_id}"))?;
                if known.is_none() {
                    let kind = mime.strip_prefix("image/").and_then(|kind| kind.split('+').next()).unwrap_or("png");
                    let name = format!("picture-{}.{kind}", pictures.len() + 1);
                    pictures.push(Picture { content_id, name, mime, data });
                }
                Ok(())
            })],
            ..RewriteStrSettings::new()
        },
    );
    rewritten.map_or_else(|_| (html.to_string(), Vec::new()), |text| (text, pictures.into_inner()))
}

#[cfg(test)]
mod tests;
