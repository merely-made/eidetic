use serde::{Deserialize, Serialize};

use super::{
    BookmarkFileFormat, BookmarkImportError, BrowserImportBatch, BrowserImportPayload,
    BrowserImportRun, detect_bookmark_file_format, parser,
};
use crate::Hash;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct IntakeSource {
    pub adapter: String,
    pub locator: Option<String>,
    pub media_type: String,
    pub bytes: Vec<u8>,
}

impl IntakeSource {
    pub fn content_hash(&self) -> Hash {
        Hash::of(&self.bytes)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum IntakeNoticeKind {
    SkippedRecord,
    UnrepresentedField,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct IntakeNotice {
    pub kind: IntakeNoticeKind,
    pub source_locator: Option<String>,
    pub message: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Intake<T> {
    pub source: IntakeSource,
    pub value: T,
    pub notices: Vec<IntakeNotice>,
}

pub fn parse_bookmark_file_to_intake(
    contents: &str,
    run: BrowserImportRun,
    source_locator: Option<String>,
) -> Result<Intake<BrowserImportBatch>, BookmarkImportError> {
    let format =
        detect_bookmark_file_format(contents).ok_or(BookmarkImportError::UnsupportedFormat)?;
    let (items, notices, adapter, media_type) = match format {
        BookmarkFileFormat::ChromeJson => {
            let (items, notices) = parser::parse_chrome_bookmark_json_with_notices(contents)?;
            (
                items,
                notices,
                "browser-bookmarks.chrome-json",
                "application/json",
            )
        },
        BookmarkFileFormat::NetscapeHtml => {
            let (items, notices) = parser::parse_netscape_bookmark_html_with_notices(contents);
            (
                items,
                notices,
                "browser-bookmarks.netscape-html",
                "text/html",
            )
        },
    };
    Ok(Intake {
        source: IntakeSource {
            adapter: adapter.into(),
            locator: source_locator,
            media_type: media_type.into(),
            bytes: contents.as_bytes().to_vec(),
        },
        value: BrowserImportBatch {
            run,
            items: items
                .into_iter()
                .map(BrowserImportPayload::Bookmark)
                .collect(),
        },
        notices,
    })
}
