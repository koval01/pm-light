//! The made-up mail the site's pictures show, in the page's language: names, subjects, dates and a body, which the app
//! takes from Proton and so does not translate itself. Read from `site/sample/<language>.json`.

use serde::Deserialize;
use std::path::PathBuf;

/// A row of the list: who sent it, its subject, and the date the list shows.
pub type Row = (String, String, String);

#[derive(Deserialize)]
pub struct Sample {
    pub work: String,
    pub travel: String,
    pub rows: [Row; 5],
    /// When the open mail came, and when it deletes itself.
    pub date: String,
    pub expires: String,
    pub lines: Vec<String>,
    /// The conversation the open mail ends: who wrote each mail of it, and when.
    pub thread: [(String, String); 3],
    /// The new message: its recipients and subject.
    pub to: Vec<String>,
    pub subject: String,
    /// A search: its words, a sender, and a day to search from.
    pub search: (String, String, String),
    pub storage: String,
}

impl Sample {
    pub fn read(language: &str) -> Self {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("../site/sample/{language}.json"));
        let text = std::fs::read_to_string(path).expect("a sample of each language in site/sample");
        serde_json::from_str(&text).expect("a sample with every text")
    }
}
