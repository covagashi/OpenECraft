//! A program that follows the host of a project folder on this computer (a second editor):
//! it sends its transactions to the host and takes the host's in turn, on two threads of
//! its own, so that its window never waits for the host. The sender hands the
//! transactions over in order ([`Guest::send`]): one the host refuses (it changed the value
//! meanwhile) or does not take (the program could not write to the folder, [`Event::NotAdmitted`])
//! drops those sent after it, and the guest reads the files again after a fold of the host
//! ([`Event::Reload`]), which needs no admission. The follower asks the host for the
//! transactions it journaled ([`Request::Since`]), its own and those of the other programs;
//! when the host cannot give them it reads the files the same way. A host that is gone ends
//! both ([`Event::Gone`]): the program then takes over the folder or joins the program that did.
//!
//! [`Request::Since`]: super::Request::Since

use super::{Answer, Awaited, Client, Failed, Wake};
use crate::engine::Txn;
use crate::model::Project;
use crate::store::ProjectFolder;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::time::Duration;

/// How long a guest waits before it asks again after a fold of the host that failed.
const RETRY: Duration = Duration::from_secs(1);
/// The longest wait of the follower before it asks a host again that refused it.
const FOLLOW_BACKOFF: Duration = Duration::from_secs(5);
/// How many tries in a row the program at the host's address may answer with another key
/// ([`Failed::OtherKey`]) before the guest takes the host it joined for gone.
const OTHER_KEY_TRIES: u32 = 3;
/// How long a guest that goes waits for its sender to hand over what waits ([`Guest`]'s drop).
const CLOSE_WAIT: Duration = Duration::from_secs(5);

/// What the guest heard from the host, in order.
#[derive(Debug)]
pub enum Event {
    /// The host applied the transaction `id` and journaled it under `seq`.
    Applied { id: u64, seq: u64 },
    /// The host refused the transaction of the first id (why, in its language); those of the
    /// other ids were sent after it and are dropped. A [`Event::Reload`] follows.
    Refused { ids: Vec<u64>, why: String },
    /// A transaction the host journaled under `seq`: its own, another program's or one of this guest.
    Txn { seq: u64, txn: Txn },
    /// The project as the files hold it after a fold of the host, which holds every
    /// transaction up to `seq`: what the guest shows from now on.
    Reload { seq: u64, project: Box<Project> },
    /// The host does not take the changes of this program, which could not write to the folder
    /// ([`Failed::NotAdmitted`]): the transaction of the first id and those sent after it are
    /// dropped, and a [`Event::Reload`] follows.
    NotAdmitted { ids: Vec<u64>, why: String },
    /// The host does not answer (it closed or was killed): why.
    Gone(String),
}

/// The guest of the host of a project folder: see the module.
pub struct Guest {
    jobs: Option<Sender<Job>>,
    events: Receiver<Event>,
    stop: Arc<AtomicBool>,
    /// Closed when the sender ends (it hands over what waits first).
    sent: Option<Receiver<()>>,
    /// The name of the key of the host when it is a session of this program (a folder open in two of
    /// its windows): it answers on the thread that drops the guest, which must not wait for
    /// it then; the host answers what the guest sent before it closes ([`Awaited`]).
    in_process: Option<String>,
}

/// A transaction to send, by id, and while the host is of this program what keeps it awaited.
type Job = (u64, Txn, Option<Awaited>);

/// What the threads of a guest share.
#[derive(Clone)]
struct Link {
    client: Client,
    manifest: PathBuf,
    tell: Sender<Event>,
    wake: Wake,
}

impl Link {
    fn tell(&self, event: Event) {
        _ = self.tell.send(event);
        (self.wake)();
    }

    /// Asks the host to fold and reads the files: the number they hold and the project. The
    /// host's fold may fail for a while (a file held by another program): asked again then. A
    /// host that is not at its address ([`Failed::OtherKey`], a few times in a row) is gone.
    fn reload(&self, stop: &AtomicBool) -> Result<(u64, Box<Project>), String> {
        let mut other_key = 0;
        loop {
            match self.client.fold() {
                Ok(seq) => {
                    let loaded = ProjectFolder::open(&self.manifest).and_then(|f| f.load())?;
                    return Ok((seq, Box::new(loaded.project)));
                }
                Err(Failed::Unanswered(why)) => return Err(why),
                Err(Failed::OtherKey(why)) if other_key + 1 >= OTHER_KEY_TRIES => return Err(why),
                Err(Failed::OtherKey(_)) if !stop.load(Ordering::SeqCst) => {
                    other_key += 1;
                    std::thread::sleep(RETRY / 10);
                }
                Err(_) if !stop.load(Ordering::SeqCst) => {
                    other_key = 0;
                    std::thread::sleep(RETRY);
                }
                Err(failed) => return Err(failed.to_string()),
            }
        }
    }

    /// Reads the files again and tells it; false when the host is gone (told too).
    fn tell_reload(&self, stop: &AtomicBool) -> Option<u64> {
        match self.reload(stop) {
            Ok((seq, project)) => {
                self.tell(Event::Reload { seq, project });
                Some(seq)
            }
            Err(why) => {
                self.tell(Event::Gone(why));
                None
            }
        }
    }
}

impl Guest {
    /// Follows the host `client` joined, for the project folder of `manifest`: first sends
    /// `resend` (transactions a host before never confirmed, by id), and reads the files
    /// after a fold of the host. `wake` is called after every event.
    pub fn start(client: Client, manifest: &Path, resend: Vec<(u64, Txn)>, wake: Wake) -> std::io::Result<Guest> {
        let (jobs, todo) = mpsc::channel();
        let (tell, events) = mpsc::channel();
        let in_process = (client.host.pid == std::process::id()).then(|| client.awaited_name());
        let stop = Arc::new(AtomicBool::new(false));
        for (id, txn) in resend {
            _ = jobs.send((id, txn, in_process.as_deref().map(Awaited::new)));
        }
        let link = Link { client, manifest: manifest.to_path_buf(), tell, wake };
        let (sending, stopped) = (link.clone(), Arc::clone(&stop));
        let (done, sent) = mpsc::channel::<()>();
        std::thread::Builder::new().name("local-guest-send".into()).spawn(move || {
            let _done = done;
            send(&sending, &todo, &stopped);
        })?;
        let stopped = Arc::clone(&stop);
        std::thread::Builder::new().name("local-guest-follow".into()).spawn(move || follow(&link, &stopped))?;
        Ok(Guest { jobs: Some(jobs), events, stop, sent: Some(sent), in_process })
    }

    /// Sends the transaction `id` to the host after those sent before.
    pub fn send(&self, id: u64, txn: Txn) {
        if let Some(jobs) = &self.jobs {
            _ = jobs.send((id, txn, self.in_process.as_deref().map(Awaited::new)));
        }
    }

    /// What the host answered and published since the last call, in order.
    pub fn events(&self) -> Vec<Event> {
        self.events.try_iter().collect()
    }
}

impl Drop for Guest {
    /// Sends what waits, then ends; the follower ends after its wait for the host. It waits
    /// for the sender up to [`CLOSE_WAIT`] (the thread that drops it is a window's): a host
    /// that answers does in a moment, one whose computer went over a network not for minutes;
    /// the sender then goes on alone while the program runs. A host of this program may answer
    /// on this very thread: the sender then goes on alone at once, and the host takes what
    /// waits when it answers next, at the latest before it closes.
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        drop(self.jobs.take());
        if let Some(sent) = self.sent.take().filter(|_| self.in_process.is_none()) {
            _ = sent.recv_timeout(CLOSE_WAIT);
        }
    }
}

/// The sender: the transactions in order, until the guest goes or the host does.
fn send(link: &Link, todo: &Receiver<Job>, stop: &AtomicBool) {
    while let Ok((id, txn, _awaited)) = todo.recv() {
        let failed = match link.client.apply(&txn) {
            Ok(seq) => {
                link.tell(Event::Applied { id, seq });
                continue;
            }
            // Nothing was sent to a program with another key: the transaction waits for the host that is.
            Err(Failed::Unanswered(why) | Failed::OtherKey(why)) => return link.tell(Event::Gone(why)),
            Err(failed) => failed,
        };
        // Those sent after it were made on what the host did not take.
        let ids = std::iter::once(id).chain(todo.try_iter().map(|(id, ..)| id)).collect();
        link.tell(match failed {
            Failed::NotAdmitted(why) => Event::NotAdmitted { ids, why },
            Failed::Refused(why) | Failed::Unanswered(why) | Failed::OtherKey(why) => Event::Refused { ids, why },
        });
        if link.tell_reload(stop).is_none() {
            return;
        }
    }
}

/// The follower: asks the host for what it journaled, until the guest goes or the host does.
/// A host that refuses for a while is asked again, waiting longer each time up to
/// [`FOLLOW_BACKOFF`]: the guest follows again when it answers. A program at the host's address
/// that does not hold its key ([`Failed::OtherKey`], [`OTHER_KEY_TRIES`] times in a row) is no
/// host of the guest's: the host it joined is gone.
fn follow(link: &Link, stop: &AtomicBool) {
    let (mut after, mut epoch) = (0, 0);
    let mut backoff = Duration::ZERO;
    let mut other_key = 0;
    while !stop.load(Ordering::SeqCst) {
        let asked = link.client.since(after, epoch);
        other_key = if matches!(asked, Err(Failed::OtherKey(_))) { other_key + 1 } else { 0 };
        match asked {
            Ok(Answer::Since { txns, .. }) => {
                backoff = Duration::ZERO;
                for (seq, txn) in txns {
                    after = after.max(seq);
                    link.tell(Event::Txn { seq, txn });
                }
            }
            Ok(Answer::Gap { epoch: now, floor }) => {
                backoff = Duration::ZERO;
                let Some(seq) = link.tell_reload(stop) else { return };
                (after, epoch) = (seq.max(floor), now);
            }
            Ok(_) => {}
            Err(Failed::Unanswered(why)) => {
                if !stop.load(Ordering::SeqCst) {
                    link.tell(Event::Gone(why));
                }
                return;
            }
            Err(Failed::OtherKey(why)) if other_key >= OTHER_KEY_TRIES => {
                if !stop.load(Ordering::SeqCst) {
                    link.tell(Event::Gone(why));
                }
                return;
            }
            Err(Failed::Refused(_) | Failed::NotAdmitted(_) | Failed::OtherKey(_)) => {
                backoff = (backoff * 2).clamp(RETRY / 10, FOLLOW_BACKOFF);
                std::thread::sleep(backoff);
            }
        }
    }
}

#[cfg(test)]
mod tests;
