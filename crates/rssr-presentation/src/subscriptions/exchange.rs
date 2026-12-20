//! Destructive confirmations and document transfers for one mounted page.
//! Host tasks retain the originating page handle. A ticket is local to that page.
use super::Request;
use rssr_domain::{ConfigFingerprint, FeedRevision};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Config,
    Opml,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Confirmation {
    Remove(i64),
    ImportConfig,
}

/// Only a second press on the same revision authorizes a deletion.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Pending {
    Remove(i64, FeedRevision),
    ImportConfig,
}

/// The host forwards the accepted values unchanged to its existing backend.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Work {
    Remove { feed_id: i64, feed_title: String, expected: FeedRevision },
    ImportConfig { raw: String, expected: ConfigFingerprint },
    ImportOpml { raw: String },
    Export(Format),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Submission {
    ticket: Ticket,
    work: Work,
}

impl Submission {
    pub fn ticket(&self) -> Ticket {
        self.ticket
    }

    pub fn into_work(self) -> Work {
        self.work
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    Busy,
    NeedsSnapshot,
    Confirm,
    Run(Submission),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Operation {
    Remove(i64),
    Import(Format),
    Export(Format),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ticket {
    operation: Operation,
    sequence: u64,
}

impl Ticket {
    /// Only configuration replacement must keep waiting after unmount.
    pub fn request(self) -> Request {
        match self.operation {
            Operation::Import(Format::Config) => Request::ImportConfig,
            Operation::Remove(_) | Operation::Import(Format::Opml) | Operation::Export(_) => {
                Request::PageTask
            }
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Document {
    text: String,
    importing: Option<u64>,
    exporting: Option<u64>,
    edited_during_export: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Exchange {
    fingerprint: Option<ConfigFingerprint>,
    confirmation: Option<Pending>,
    removal: Option<(i64, u64)>,
    config: Document,
    opml: Document,
    sequence: u64,
}

impl Exchange {
    pub fn confirmation(&self) -> Option<Confirmation> {
        match self.confirmation.as_ref()? {
            Pending::Remove(id, _) => Some(Confirmation::Remove(*id)),
            Pending::ImportConfig => Some(Confirmation::ImportConfig),
        }
    }

    pub fn removing(&self) -> Option<i64> {
        self.removal.map(|(id, _)| id)
    }

    pub fn fingerprint(&self) -> Option<&ConfigFingerprint> {
        self.fingerprint.as_ref()
    }

    /// True when a changed snapshot invalidated a pending destructive action.
    pub fn show_snapshot(&mut self, fingerprint: ConfigFingerprint) -> bool {
        let changed = self.fingerprint.as_ref().is_some_and(|old| *old != fingerprint);
        self.fingerprint = Some(fingerprint);
        changed && self.confirmation.take().is_some()
    }

    /// Other accepted actions can withdraw a prompt, never an in-flight write.
    pub fn dismiss(&mut self) {
        self.confirmation = None;
    }

    pub fn cancel_remove(&mut self, id: i64) -> bool {
        if self.confirmation() != Some(Confirmation::Remove(id)) {
            return false;
        }
        self.dismiss();
        true
    }

    pub fn remove(&mut self, feed_id: i64, feed_title: &str, expected: FeedRevision) -> Decision {
        if self.removal.is_some() {
            return Decision::Busy;
        }
        if !matches!(
            &self.confirmation,
            Some(Pending::Remove(id, revision)) if *id == feed_id && revision == &expected
        ) {
            self.confirmation = Some(Pending::Remove(feed_id, expected));
            return Decision::Confirm;
        }
        let sequence = self.next();
        self.dismiss();
        self.removal = Some((feed_id, sequence));
        Decision::Run(Submission {
            ticket: Ticket { operation: Operation::Remove(feed_id), sequence },
            work: Work::Remove { feed_id, feed_title: feed_title.to_owned(), expected },
        })
    }

    fn document(&self, format: Format) -> &Document {
        match format {
            Format::Config => &self.config,
            Format::Opml => &self.opml,
        }
    }

    fn document_mut(&mut self, format: Format) -> &mut Document {
        match format {
            Format::Config => &mut self.config,
            Format::Opml => &mut self.opml,
        }
    }

    pub fn text(&self, format: Format) -> &str {
        &self.document(format).text
    }

    pub fn change_text(&mut self, format: Format, text: String) {
        self.dismiss();
        let document = self.document_mut(format);
        document.edited_during_export = document.exporting.is_some();
        document.text = text;
    }

    pub fn importing(&self, format: Format) -> bool {
        self.document(format).importing.is_some()
    }

    pub fn exporting(&self, format: Format) -> bool {
        self.document(format).exporting.is_some()
    }

    pub fn import_config(&mut self) -> Decision {
        if self.importing(Format::Config) {
            return Decision::Busy;
        }
        if self.fingerprint.is_none() {
            self.dismiss();
            return Decision::NeedsSnapshot;
        }
        if self.confirmation != Some(Pending::ImportConfig) {
            self.confirmation = Some(Pending::ImportConfig);
            return Decision::Confirm;
        }
        let sequence = self.next();
        self.dismiss();
        self.config.importing = Some(sequence);
        Decision::Run(Submission {
            ticket: Ticket { operation: Operation::Import(Format::Config), sequence },
            work: Work::ImportConfig {
                raw: self.config.text.clone(),
                expected: self.fingerprint.clone().expect("checked above"),
            },
        })
    }

    /// OPML is additive and does not require replacement confirmation.
    pub fn import_opml(&mut self) -> Option<Submission> {
        if self.importing(Format::Opml) {
            return None;
        }
        self.dismiss();
        let sequence = self.next();
        self.opml.importing = Some(sequence);
        Some(Submission {
            ticket: Ticket { operation: Operation::Import(Format::Opml), sequence },
            work: Work::ImportOpml { raw: self.opml.text.clone() },
        })
    }

    pub fn export(&mut self, format: Format) -> Option<Submission> {
        if self.exporting(format) {
            return None;
        }
        self.dismiss();
        let sequence = self.next();
        let document = self.document_mut(format);
        document.exporting = Some(sequence);
        document.edited_during_export = false;
        Some(Submission {
            ticket: Ticket { operation: Operation::Export(format), sequence },
            work: Work::Export(format),
        })
    }

    /// Call once for the whole batch, including failures and unknown outcomes.
    /// Pass text only on a successful export. False discards the entire batch,
    /// including any accompanying untagged status or reload.
    pub fn finish(&mut self, ticket: Ticket, exported: Option<String>) -> bool {
        let id = ticket.sequence;
        match ticket.operation {
            Operation::Remove(feed_id) => {
                if self.removal != Some((feed_id, id)) {
                    return false;
                }
                self.removal = None;
            }
            Operation::Import(format) => {
                let document = self.document_mut(format);
                if document.importing != Some(id) {
                    return false;
                }
                document.importing = None;
            }
            Operation::Export(format) => {
                let document = self.document_mut(format);
                if document.exporting != Some(id) {
                    return false;
                }
                document.exporting = None;
                if std::mem::take(&mut document.edited_during_export) {
                    return false;
                }
                if let Some(text) = exported {
                    document.text = text;
                    if format == Format::Config && self.confirmation == Some(Pending::ImportConfig)
                    {
                        self.dismiss();
                    }
                }
            }
        }
        true
    }

    fn next(&mut self) -> u64 {
        self.sequence = self.sequence.wrapping_add(1);
        self.sequence
    }
}
