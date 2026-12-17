//! Hidden, permanent ids of the objects of a project (ADR 0001): a 64-bit integer
//! `client × 2^47 + counter`, a 16-bit client number in the high bits and a 47-bit
//! counter. A local install is client 0, so its ids are 1, 2, 3 and so on; a user,
//! device, agent or branch that joins a shared project takes the lowest unused number of
//! the project's client table ([`Clients`]) and keeps it, so offline edits never collide.
//! A working copy of a project folder takes a number of its own
//! ([`crate::working_copy`]). The top bit of the counter marks an id that is not counted but
//! follows from that of another object ([`derived`]).
//! The objects of a project and its devices: [`crate::identity`]. Names (device tags, page names, cable tags) stay the readable identity and may
//! change; the id of an object does not.

use openecraft_i18n::tr;
use serde::{Deserialize, Serialize};

/// Bits of the counter; the client number sits above them.
pub const CLIENT_SHIFT: u32 = 47;
/// Largest counter of a client.
pub const COUNTER_MAX: u64 = (1 << CLIENT_SHIFT) - 1;

/// The id of the `counter`-th object of `client`.
pub fn make(client: u16, counter: u64) -> u64 {
    (u64::from(client) << CLIENT_SHIFT) | (counter & COUNTER_MAX)
}

/// The client that created an object.
pub fn client_of(id: u64) -> u16 {
    (id >> CLIENT_SHIFT) as u16
}

/// The counter part of an id.
pub fn counter_of(id: u64) -> u64 {
    id & COUNTER_MAX
}

/// The bit of the counter that marks an id derived from that of another object.
const DERIVED: u64 = 1 << (CLIENT_SHIFT - 1);

/// The id of the one object that belongs to the object `id`, the point placed for the number of a
/// wire: not counted but derived, so that two computers or branches that place it by themselves
/// give it the same one. `None` for an id that is derived itself.
pub fn derived(id: u64) -> Option<u64> {
    (id != 0 && given_counter(id).is_some()).then_some(id | DERIVED)
}

/// The counter of an id a client counted; `None` for a [`derived`] one, which the next free id
/// is not to follow.
pub fn given_counter(id: u64) -> Option<u64> {
    Some(counter_of(id)).filter(|counter| counter & DERIVED == 0)
}

/// Who a client number stands for.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Client {
    pub number: u16,
    /// Always written: versions before 3.28 need it to read the table.
    #[serde(default)]
    pub name: String,
    /// The computer of a working copy that took the number ([`crate::working_copy`]).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub computer: String,
}

/// The client table of a project: every number in use and who has it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Clients(pub Vec<Client>);

impl Default for Clients {
    /// The local install, client 0.
    fn default() -> Self {
        Clients(vec![Client { number: 0, name: "local".into(), computer: String::new() }])
    }
}

impl Clients {
    pub fn get(&self, number: u16) -> Option<&Client> {
        self.0.iter().find(|c| c.number == number)
    }

    /// The client a computer took.
    pub fn of_computer(&self, computer: &str) -> Option<&Client> {
        self.0.iter().find(|c| !c.computer.is_empty() && c.computer == computer)
    }

    /// Gives `name` the lowest unused number, so that the high numbers working copies
    /// pick at random do not fill the table.
    pub fn join(&mut self, name: &str) -> Result<u16, String> {
        let number = (0..=u16::MAX).find(|n| self.get(*n).is_none()).ok_or_else(|| tr("The client table is full"))?;
        self.add(Client { number, name: name.into(), computer: String::new() });
        Ok(number)
    }

    /// Puts `client` in the table, which stays sorted by number; one of the same number
    /// is replaced.
    pub fn add(&mut self, client: Client) {
        match self.0.binary_search_by_key(&client.number, |c| c.number) {
            Ok(at) => self.0[at] = client,
            Err(at) => self.0.insert(at, client),
        }
    }
}

/// The globally unique identifier of an object in exchange files (a UUID of version 8,
/// RFC 9562): derived from the ID of the project and the id of the object, so nothing is
/// stored and the same object always gets the same one. The object's id is kept in it,
/// so that [`object_of_guid`] finds it again, also when the object was deleted since.
pub fn guid(project: &str, id: u64) -> String {
    let (hi, lo) = (project_bits(project) | ((id >> 62) & 1), (2 << 62) | (id & ((1 << 62) - 1)));
    format!("{:08x}-{:04x}-{:04x}-{:04x}-{:012x}", hi >> 32, (hi >> 16) & 0xffff, hi & 0xffff, lo >> 48, lo & 0xffff_ffff_ffff)
}

/// The id of the object a [`guid`] of the project `project` names; `None` for another
/// text, also a GUID of another project, and for every text when the project has no ID
/// (a file of an older version: the GUIDs of all of them are alike).
pub fn object_of_guid(project: &str, guid: &str) -> Option<u64> {
    if project.is_empty() {
        return None;
    }
    let hex: String = guid.trim().chars().filter(|c| *c != '-').collect();
    if hex.len() != 32 || guid.trim().len() != 36 {
        return None;
    }
    let hi = u64::from_str_radix(&hex[..16], 16).ok()?;
    let lo = u64::from_str_radix(&hex[16..], 16).ok()?;
    (hi & !1 == project_bits(project) && lo >> 62 == 2).then_some(((hi & 1) << 62) | (lo & ((1 << 62) - 1)))
}

/// The high half of the GUIDs of a project: a hash of its ID with the version 8, the
/// lowest bit left for the object id.
fn project_bits(project: &str) -> u64 {
    let h = project.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3));
    (h & !0xf000 & !1) | 0x8000
}

#[cfg(test)]
mod tests;
