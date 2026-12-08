// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! A writer bound through its persona's signed documents (D53). The
//! header names the persona; the directory says whether that persona lists
//! the operation's signer as an author key, and on which device.

use insigne::Uuid;
use insigne::document::directory::{Directory, Unlisted};
use p2panda_core::Operation;

use super::NamesPersona;

/// A writer its persona's documents list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListedWriter {
    /// The persona, by its document's id.
    pub persona: Uuid,
    /// The persona's master key: the stable subject.
    pub master: [u8; 32],
    /// The device that lists the writer.
    pub tag: String,
    /// The label it is listed under.
    pub label: String,
}

/// Why a writer is not bound to the persona its operation names.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum WriterUnlisted {
    /// The header names no persona.
    #[error("the operation names no persona")]
    Unnamed,
    /// No held document lists the writer: the documents may not have
    /// arrived, and the operation waits for them.
    #[error("no held document lists the writer yet")]
    NotYet,
    /// The named persona does not list the writer and another does.
    #[error("another persona lists the writer; the named one does not")]
    ByAnother,
    /// The named persona lists the writer in more than one place.
    #[error("the named persona lists the writer in more than one place")]
    Contested,
}

impl WriterUnlisted {
    /// Stable refusal code for domain admission receipts.
    pub fn code(self) -> &'static str {
        match self {
            Self::Unnamed => "writer-persona-unnamed",
            Self::NotYet => "writer-not-yet-listed",
            Self::ByAnother => "writer-listed-by-another",
            Self::Contested => "writer-contested",
        }
    }
}

/// The device of the persona with master key `master` that lists `writer`
/// as an author key.
///
/// # Errors
///
/// [`WriterUnlisted`].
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

/// The listed writer of `operation`, by the persona its header names.
///
/// # Errors
///
/// [`WriterUnlisted`].
pub fn operation_writer<E: NamesPersona>(
    directory: &Directory,
    operation: &Operation<E>,
) -> Result<ListedWriter, WriterUnlisted> {
    let master = operation.header.extensions.persona_key();
    let master = master.ok_or(WriterUnlisted::Unnamed)?;
    listed_writer(directory, &master, operation.header.verifying_key.as_bytes())
}

#[cfg(test)]
mod tests;
