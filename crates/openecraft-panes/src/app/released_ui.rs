//! The prompt of an edit that would change released pages: the next revision keeps what they look like,
//! unlocks them and takes the change, all as one undo step (`docs/features/revisions-and-review.md`).

use crate::session::Session;
use openecraft_core::model::{released::Refusal, Project};

pub type Retry = Box<dyn Fn(&mut Project) -> Result<(), String>>;

/// The edit that waits for the answer: what it is called in the history, the pages it would change and how to make it again
/// once they are unlocked.
pub struct Prompt {
    pub command: &'static str,
    pub refusal: Refusal,
    pub retry: Retry,
    pub error: Option<String>,
}

/// Makes the edit of `prompt` in the next revision as one undo step named after its command: the next revision is
/// started for the released pages of the prompt (`revision::start_next`), then the edit is made on them. When either
/// fails nothing changes. `author` signs the revision: the user name of the front end (`settings::signer`).
pub fn start_revision(session: &mut Session, prompt: &Prompt, date: &str, author: &str) -> Result<(), String> {
    super::edit_copy(session, prompt.command, |prj| {
        openecraft_core::revision::start_next(prj, &prompt.refusal.pages, date, author)?;
        (prompt.retry)(prj)
    })
}
