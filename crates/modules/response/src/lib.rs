//! M09 Pendataan: dokumen isian, riwayat peristiwa, status, media. Juga sisi server dari
//! M12: tautan dan sesi responden.
//!
//! Modul lain hanya boleh memanggil antarmuka publik crate ini, bukan tabelnya.

mod access;
mod document;
mod links;
mod media;

pub use access::{
    Opened, RespondentSession, StartRequest, find_link, link_running, open_link, rate,
    request_email_code, resume, session, start,
};
pub use document::{
    Aggregate, Answers, Author, AuthorKind, Channel, Document, DocumentFilter, DocumentPage,
    HistoryItem, NewVisit, Outcome, Status, StatusChange, Visit, aggregate, answers, change_status,
    create_repeat, ensure, events, fast_limit, final_documents, finalize, get, hand_over, holders,
    list, open_held, prepare, push, status_history, submit, submitted, view, visit, visits,
};
pub use links::{
    AccessLink, Candidate, Invitation, LinkKind, NewGenericLink, Verification, candidates,
    create_generic, create_unique, decide_candidate, invitations, list_links, reissue, revoke,
};
pub use media::{Media, load_media, save_media};
