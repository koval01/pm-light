//! A mail's pictures put into its page, within a limit.
//!
//! One picture may be named in many places, and each of them held all of it: a mail of a few hundred kilobytes with one
//! large picture, named thousands of times, filled the computer's memory. So a short address stands in for a picture
//! while the mail is cleaned, and the picture itself comes last, as long as the page stays within its limit.

use std::fmt::Write as _;

/// The letters all the pictures of one page may take, each counted at every place it stands.
pub const MOST_PLACED: usize = 64 * 1024 * 1024;
/// What stands in for a picture, before its number. The cleaner lets it through as a picture of the mail's own.
const STAND_IN: &str = "data:image/placed,";
const END: char = ';';

#[derive(Default)]
pub struct Placed {
    pictures: Vec<String>,
    letters: usize,
}

impl Placed {
    /// Puts a short address in place of every `reference`, for the picture `address` to come there. Nothing when the
    /// mail does not name it, or when the page would grow past its limit.
    pub fn stand_in(&mut self, html: &str, reference: &str, address: String) -> Option<String> {
        if reference.is_empty() {
            return None;
        }
        let places = html.matches(reference).count();
        let letters = places.checked_mul(address.len())?.checked_add(self.letters)?;
        if places == 0 || letters > MOST_PLACED {
            return None;
        }
        self.letters = letters;
        self.pictures.push(address);
        Some(html.replace(reference, &format!("{STAND_IN}{}{END}", self.pictures.len() - 1)))
    }

    /// The cleaned page with its pictures in it. Counted again here: reading broken markup may copy an element, and a
    /// mail can write such an address itself.
    #[must_use]
    pub fn fill(&self, page: &str) -> String {
        let mut out = String::with_capacity(page.len());
        let mut left = MOST_PLACED;
        let mut rest = page;
        while let Some((before, after)) = rest.split_once(STAND_IN) {
            out.push_str(before);
            let known = after
                .split_once(END)
                .and_then(|(number, after)| Some((self.pictures.get(number.parse::<usize>().ok()?)?, after)));
            let Some((picture, after)) = known else {
                out.push_str(STAND_IN);
                rest = after;
                continue;
            };
            rest = after;
            if let Some(less) = left.checked_sub(picture.len()) {
                left = less;
                out.push_str(picture);
            } else {
                let _ = write!(out, "{STAND_IN}{END}");
            }
        }
        out.push_str(rest);
        out
    }
}

#[cfg(test)]
mod tests;
