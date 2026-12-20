use insigne::Uuid;
use insigne::document::directory::{Directory, Unlisted};
use p2panda_core::Operation;

use super::NamesPersona;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListedWriter {
    pub persona: Uuid,
    pub master: [u8; 32],
    pub tag: String,
    pub label: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum WriterUnlisted {
    #[error("the operation names no persona")]
    Unnamed,
    #[error("no held document lists the writer yet")]
    NotYet,
    #[error("another persona lists the writer; the named one does not")]
    ByAnother,
    #[error("the named persona lists the writer in more than one place")]
    Contested,
}

impl WriterUnlisted {
    pub fn code(self) -> &'static str {
        match self {
            Self::Unnamed => "writer-persona-unnamed",
            Self::NotYet => "writer-not-yet-listed",
            Self::ByAnother => "writer-listed-by-another",
            Self::Contested => "writer-contested",
        }
    }
}

pub fn listed_writer(
    directory: &Directory,
    master: &[u8; 32],
    writer: &[u8; 32],
) -> Result<ListedWriter, WriterUnlisted> {
    let persona = insigne::persona_uuid(master);
    match directory.author_of(&persona, writer) {
        Ok(listed) => Ok(ListedWriter {
            persona,
            master: *master,
            tag: listed.tag().into(),
            label: listed.label().into(),
        }),
        Err(Unlisted::Contested) => Err(WriterUnlisted::Contested),
        Err(Unlisted::Absent) => match directory.author(writer) {
            Err(Unlisted::Absent) => Err(WriterUnlisted::NotYet),
            _ => Err(WriterUnlisted::ByAnother),
        },
    }
}

pub fn operation_writer<E: NamesPersona>(
    directory: &Directory,
    operation: &Operation<E>,
) -> Result<ListedWriter, WriterUnlisted> {
    let master = operation.header.extensions.persona_key();
    let master = master.ok_or(WriterUnlisted::Unnamed)?;
    listed_writer(directory, &master, operation.header.verifying_key.as_bytes())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum PresentationFault {
    #[error("the presenting operation names no persona")]
    Unnamed,
    #[error("the presented documents do not verify")]
    Unverified,
    #[error("the presented persona is not the one the operation names")]
    OtherPersona,
    #[error("the presented device document does not list the author")]
    AuthorUnlisted,
}

impl PresentationFault {
    pub fn code(self) -> &'static str {
        match self {
            Self::Unnamed => "device-documents-unnamed",
            Self::Unverified => "invalid-device-documents",
            Self::OtherPersona => "device-documents-other-persona",
            Self::AuthorUnlisted => "device-documents-unlisted-author",
        }
    }
}

pub fn presents(
    author: [u8; 32],
    named: Option<[u8; 32]>,
    persona_document: &str,
    device_document: &str,
) -> Result<ListedWriter, PresentationFault> {
    let named = named.ok_or(PresentationFault::Unnamed)?;
    let mut directory = Directory::new();
    directory
        .take_persona(persona_document)
        .map_err(|_| PresentationFault::Unverified)?;
    if directory.persona(&insigne::persona_uuid(&named)).is_none() {
        return Err(PresentationFault::OtherPersona);
    }
    directory
        .take_device(device_document)
        .map_err(|_| PresentationFault::Unverified)?;
    listed_writer(&directory, &named, &author).map_err(|_| PresentationFault::AuthorUnlisted)
}

#[cfg(test)]
mod tests;
