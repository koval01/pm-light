//! Whether a mail says anything about colour.
//!
//! One that does not is drawn in the app's own colours, so it can be dark in a dark window with nothing lost. Any other
//! stays as its sender made it: black text set by the mail would vanish on a dark page.
//!
//! Told by what is known to have no colour, not by what is known to have one: whatever is not on the lists here, or
//! cannot be read, counts as a colour.

use crate::text::decode_entities;
use cssparser::{ParseError, Parser, ParserInput, Token};
use lol_html::{HtmlRewriter, Settings, element, html_content::Element, text};
use std::cell::RefCell;

/// Properties that paint nothing, whatever their value.
const COLOURLESS: &[&str] = &[
    "-ms-text-size-adjust",
    "-webkit-text-size-adjust",
    "border-collapse",
    "border-radius",
    "border-spacing",
    "box-sizing",
    "clear",
    "direction",
    "display",
    "float",
    "font",
    "font-family",
    "font-feature-settings",
    "font-kerning",
    "font-size",
    "font-stretch",
    "font-style",
    "font-variant",
    "font-variant-caps",
    "font-variant-ligatures",
    "font-weight",
    "height",
    "hyphens",
    "letter-spacing",
    "line-break",
    "line-height",
    "list-style-position",
    "list-style-type",
    "margin",
    "margin-bottom",
    "margin-left",
    "margin-right",
    "margin-top",
    "max-height",
    "max-width",
    "min-height",
    "min-width",
    "orphans",
    "overflow-wrap",
    "padding",
    "padding-bottom",
    "padding-left",
    "padding-right",
    "padding-top",
    "tab-size",
    "table-layout",
    "text-align",
    "text-decoration-line",
    "text-indent",
    "text-size-adjust",
    "text-transform",
    "vertical-align",
    "white-space",
    "widows",
    "width",
    "word-break",
    "word-spacing",
    "word-wrap",
];

/// Properties that may name a colour among other words, and then do.
const MAY_NAME_ONE: &[&str] =
    &["border", "border-bottom", "border-left", "border-right", "border-top", "outline", "text-decoration"];

/// The words of those that are no colour. Without one they take the text's, which the app sets.
const NO_COLOUR: &[&str] = &[
    "dashed",
    "dotted",
    "double",
    "hidden",
    "important",
    "line-through",
    "medium",
    "none",
    "overline",
    "solid",
    "thick",
    "thin",
    "underline",
];

fn among(list: &[&str], name: &str) -> bool {
    list.iter().any(|known| known.eq_ignore_ascii_case(name))
}

/// The rest of a declaration, through its `;` or the end, with nothing in it that is or may be a colour.
fn colourless_value(parser: &mut Parser<'_, '_>, names_one: bool) -> bool {
    while let Ok(token) = parser.next() {
        match token {
            Token::Semicolon => return true,
            Token::Ident(word) if names_one && !among(NO_COLOUR, word) => return false,
            Token::Ident(_)
            | Token::Number { .. }
            | Token::Percentage { .. }
            | Token::Dimension { .. }
            | Token::QuotedString(_)
            | Token::Comma
            | Token::Delim('!' | '/') => {}
            _ => return false,
        }
    }
    true
}

fn colourless_declarations(parser: &mut Parser<'_, '_>) -> bool {
    while let Ok(token) = parser.next().cloned() {
        let names_one = match token {
            Token::Semicolon => continue,
            Token::Ident(name) if among(MAY_NAME_ONE, &name) => true,
            Token::Ident(name) if among(COLOURLESS, &name) => false,
            _ => return false,
        };
        if parser.expect_colon().is_err() || !colourless_value(parser, names_one) {
            return false;
        }
    }
    true
}

fn colourless_style(style: &str) -> bool {
    let style = decode_entities(style);
    let mut input = ParserInput::new(&style);
    colourless_declarations(&mut Parser::new(&mut input))
}

/// A `<style>` of plain rules alone. An at-rule may hold anything, and is not looked into.
fn colourless_sheet(sheet: &str) -> bool {
    let mut input = ParserInput::new(sheet);
    let mut parser = Parser::new(&mut input);
    while let Ok(token) = parser.next().cloned() {
        match token {
            Token::AtKeyword(_) => return false,
            Token::CurlyBracketBlock => {
                let plain = parser
                    .parse_nested_block(|block| Ok::<bool, ParseError<'_, ()>>(colourless_declarations(block)))
                    .unwrap_or(false);
                if !plain {
                    return false;
                }
            }
            _ => {}
        }
    }
    true
}

fn colourless_element(element: &Element<'_, '_>) -> bool {
    // A browser paints a mark yellow with black words by itself.
    element.tag_name() != "mark"
        && !["bgcolor", "color", "background"].iter().any(|name| element.has_attribute(name))
        && element.get_attribute("style").is_none_or(|style| colourless_style(&style))
}

/// Whether a cleaned mail sets a colour anywhere, or may.
#[must_use]
pub fn sets_colours(html: &str) -> bool {
    let sheet = RefCell::new(String::new());
    // The first colour ends the reading as an error: most newsletters have one near their top.
    let judge = |colourless: bool| if colourless { Ok(()) } else { Err("a colour".into()) };
    let mut reader = HtmlRewriter::new(
        Settings {
            element_content_handlers: vec![
                element!("*", |el| judge(colourless_element(el))),
                text!("style", |chunk| {
                    sheet.borrow_mut().push_str(chunk.as_str());
                    if chunk.last_in_text_node() { judge(colourless_sheet(&sheet.take())) } else { Ok(()) }
                }),
            ],
            ..Settings::new()
        },
        |_: &[u8]| (),
    );
    // What could not be read counts as a colour too.
    reader.write(html.as_bytes()).and_then(|()| reader.end()).is_err()
}

#[cfg(test)]
mod tests;
