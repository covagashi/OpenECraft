# Collaboration

How several people work on one project: the four modes, co-authoring, a host on a network share and mark-up through the server.

| Mode | Runs | Storage |
| --- | --- | --- |
| Solo | Engine in the app | Project folder |
| Shared folder | The app of the first user to open the project hosts it for the others | Project folder on a network share |
| Team server | One server program on a machine in the network | A project folder per project |
| Enterprise | Several nodes, workers for heavy jobs | Project folders |

Co-authoring works as in Microsoft 365 or Google Docs: one server process per open project puts every operation in
order and sends it to everyone; each client applies its own edits at once and rolls back the rare one the server
rejects.

- **Object locks** ([ADR 0016](../adr/0016-object-locks.md)): an edit that starts (a drag, a grip, a text edit, a
  property dialog) locks the objects it changes in the writer's lock table, by ObjectId. Others see them marked and
  cannot edit them until the edit ends, the holder disconnects or a 30 s lease runs out; an operation on an object
  another client holds is rejected with the holder's name. Locks belong to objects, not files: two people edit
  different symbols of one page at once, and the writer writes the page file with both changes.
- **Conflicts per property:** edits made offline and replayed later, branches and git merges never conflict on
  different objects or properties. For the same property the user decides, in every mode: a replay or merge shows
  both values per object and property, and in live editing, where locks make it rare (a lease that ran out, an
  edit made without a lock), the writer holds the later edit back and shows its author both values; the author
  decides which stays.
- **Deleted objects:** an edit to an object someone else has deleted is rejected, and its author is told.
- **Automatic names are given by the host.** An operation that needs the next free device tag, wire number or page
  number asks for it, and the host fills it in when it puts the operation in order. Two people inserting a contactor
  at the same moment therefore get `-K5` and `-K6`, not two `-K5` that would be merged into one device.
- **Presence and offline:** live cursors, selections and locked objects; offline edits are replayed on reconnect;
  bulk operations lock every object they touch or are refused; released revisions are write-protected.
- **Client numbers:** each user, device, agent or branch that joins gets the lowest unused one (section
  [IDs](ids-and-names.md#ids)), so offline edits never collide.
- **Protocol:** versioned WebSocket messages `Join`, `Ops`, `Ack` / `Reject`, `Broadcast`, `Presence`, `Results` and
  `Fetch`. Today's page-lock server keeps working until co-authoring ships.

## Collaboration on a network share

Several people can work on one project folder on a network share without a server. The app of one of them hosts the
session, as the team server would; the others join it.

1. **Host.** The first user to open the project becomes the host. Their app writes a session file into the project
   folder with its address, port, a session key, the fingerprint of its certificate and a heartbeat time it renews
   every few seconds.
2. **Guests.** Whoever opens the project next reads the session file and connects directly to the host over the
   local network, with the protocol of the team server. Each guest gets its own client number.
3. **One writer.** Only the host writes the project's files and operation journal on the share
   ([ADR 0015](../adr/0015-json-project-store.md)); guests never write them. The host also holds the object locks.
4. **Editing.** Guests see their own edits at once; the host puts every edit in order and sends it to all.
   Conflicts on one property are decided by the user, as on the server. Others' edits arrive within 1 to 5 ms on a local network.
5. **Handing over.** When the host closes the project, it hands the role to a connected guest, which already holds
   the current state and takes over writing.
6. **Host crash.** When the heartbeat is older than the lease (2 minutes by default), a guest takes over: it finishes or rolls back the
   old host's save journal, replays its operation journal (each edit reached the share before the old host confirmed
   it; the new host keeps whichever is further, that journal or the edits it received), and guests resend the edits the old host had not
   confirmed. The old host's locks end with it.
   - The host keeps its session file (`.session/<n>.json`, `n` the session number) current, so whoever takes over knows where it stands: host
     computer, user and client number, session number, start time and last heartbeat, the number of the last
     folded operation and the current journal segment, whether a save is in progress and which files it names,
     the address guests connect to, and the app version. A takeover appends who took over from whom, when and why.
     The session is a lease kept in files only, never in locks of the file server ([ADR 0008](../adr/0008-network-share-collaboration.md#review-2026-12-03-file-lease)):
     the host renews its file every 15 s, and a guest takes over by creating the next number with exclusive create
     once the lease has expired, so two guests trying at once get one winner.
   - Every takeover raises the session number. A host lists `.session/` before every save and every renewal; when it finds a higher number than its own,
     for example after its network came back, stops writing at once and rejoins as a guest, so two hosts never
     write at the same time.
   - Checking the number is not enough on its own: a host that stalls after its check (a paused virtual machine, a
     long garbage collection of the file server) can still finish a write after the takeover, and an atomic rename
     does not stop it. Saves are therefore staged in `.save/<n>/`, and a new host first moves the old host's staging
     folder aside, so a host that wakes in the middle of a save has nothing left to rename; the new host finishes
     the save from the folder moved aside, by the save journal and the hashes of the files, and a guest or a tool
     that only reads leaves it to the new host (built with 3.26 PR 5c,
     `store::fold::apply_staged`, [storage.md](storage.md#storage)). Item
     [5.11](../roadmap/phase-5-co-authoring.md#5-11) proves it by failure tests on Windows Server, Samba and a NAS: a host
     stalled in the middle of a save, or a laptop that sleeps and wakes, cannot change a file after a guest took over.
7. **Permanent owner.** A project can name one machine that hosts whenever it runs, such as the lead engineer's
   computer or an always-on workstation. Others then join it.

**Safety.** Only people who can read the share can read the session key and join. The connection is encrypted, and
guests check the host's certificate against the fingerprint in the session file, so no other machine can pose as
the host. Built so far (3.26 PR 5d, `store::share`) with the key alone: host and guest each prove that they know
the key of the session file before a request passes, without sending it, and every message is then encrypted and
carries a keyed hash, so no other machine poses as the host or a guest; a certificate (and with it forward
secrecy) needs a crate the workspace does not have yet. See [Security of the connections](#security-of-the-connections)
for what this protects and what it does not.

### Security of the connections

The connections of a share and of one computer (`store::share::wire`, `store::local`) are built against this threat:
a machine on the same network that cannot read the share must not read or change the operations it carries, pose
as the host or a guest, or replay what it recorded; and a person who may only read the share must not change the
project through the host.

- **The key and the random numbers of the handshake come from the operating system** (`getrandom`, in the browser its
  `crypto.getRandomValues`). When it gives none, nothing is hosted. The random numbers of `uuid::random` (the hash
  seeds of std) are kept for names that are not secret.
- **The handshake** (`OECSHARE/2`): the guest sends the protocol, the host a random number, the guest its own random
  number and its proof of the key, and only then the host its proof: a host answers nobody who does not hold the
  key with anything keyed by it, so a scanner gets no hash of the key to guess against. Proofs and keys are keyed
  BLAKE3 hashes of the transcript (protocol and version, both random numbers), so a changed version or a recorded
  handshake fails. The whole handshake has one deadline of 3 seconds, not one per read. A host that refuses a
  guest's proof answers with random bytes where its proof would be, so the guest tells a wrong key from a
  connection the host cut off or closed (tried again a few times, waiting longer each time: nothing was sent yet).
  A wrong key means that the program at the host's address is not the host the guest joined (a new host at its
  port): the guest keeps its transactions, takes the host for gone after a few tries in a row and reads the session
  file again to join the one that is.
- **The messages**: per direction a cipher key and a hash key derived from the key and the transcript; each message
  is encrypted with the BLAKE3 output of its number and carries a keyed hash of its number, length and bytes. Its
  length is checked by a hash of its own before the message is read, and the message is read as it arrives: a
  changed length costs the host no memory and no wait.
- **Writing needs more than reading.** The key lies in a file of the share, which everyone who may read the folder
  reads. A guest therefore also writes an admission into `.session/guests-<n>/` (a random name, the hash of a secret
  of its own) and sends the name and the secret with every transaction; the host checks them against the file, read
  again after 5 seconds, so that an admission removed from the folder admits nothing more from then on; only one that
  is gone or holds another hash admits no more: while the share cannot give the file (a reconnect), the host keeps
  what it read before, or answers nothing when it never read it, and the guest sends the transaction again. A program
  keeps its admission for every join of one session instead of writing a new one each time, and writes it only once it
  changes the project: a commit of git or a command line run that only reads leaves none. A fold needs none (it
  writes only what the host journaled), nor following the host: who may only read the folder follows the host and
  reads the files after a fold, and its changes are answered as not admitted, told once and taken back by reading the
  files again, never sent again. One computer does the same in `.session/guests-local/`, emptied by every host that
  starts and removed with it: a user of a terminal server who may only read the folder reads `local.json` too.
- **The connections that have not proved the key** take at most 2 of one address (an IPv6 network of 64 bits counts
  as one) and 16 in all of the 64 the host serves, counted before a place is taken. A new one beyond either cuts off
  the oldest that is older than half a second instead of being refused, so that slow handshakes of machines without
  the key do not keep out a guest; when all are younger it is closed at once, so that peers that reconnect fast cut
  off no guest whose handshake began. A connection cut off counts until its thread ends: an address holds at most 4
  places however fast it reconnects, all of them at most 32. The host listens on the address it names in the session
  file only, not on every network of its computer.
- **Handing over** empties the key of the session file. **One computer** uses the same handshake on 127.0.0.1 with
  the key of `.session/local.json`, which names its computer: a program never sends the key to whoever listens at a
  port, and a session file of another computer (whose lock a share shows) is not joined.

Limits, accepted until a crate for an exchange of keys or a certificate builds for every target of core:

- **The key is a shared secret, not a certificate.** Whoever reads the session file can decrypt the connections,
  pose as the host to the guests, and with a copy read later decrypt what was recorded (no forward secrecy). On a
  share whose traffic is not encrypted (SMB without encryption, NFS without `krb5p`) a machine that records the
  network reads the file as it goes by, and with it everything: **such a share must be encrypted** (SMB 3
  encryption, NFS with `krb5p`) where the network is not trusted. The same holds for the admission of a guest,
  which crosses the encrypted connection.
- A guest is any program that holds the key and could write to the folder; a guest can answer other guests as the
  host would if it takes the host's address on the network.
- A session file left by a host that crashed keeps its key until the next host removes it.
- The key stays in memory as text in some places (session files, announcements) and may end up in a crash dump; the
  key itself is overwritten when it goes, and the requests a host has not answered are counted by a name of the key.
- A connection that proved the key waits a minute per read; only holders of the key can keep one open.
- The handshakes are not authenticated before they end: a machine with more than 8 addresses (or IPv6 networks of
  64 bits) that opens new handshakes faster than every half second on each of 16 places keeps a guest's new
  connections out while it does (the guest finds no host and joins again, its transactions kept); so does a machine
  that floods from the address a guest shares with it (the same computer, the same NAT). A guest whose handshake
  began is not cut off by it.
- Who may only read the folder can still make the host fold (it writes only what the host journaled, at the cost of
  the share's time) and follow it. An admission removed from the folder admits nothing more after at most 5 seconds;
  one left by a program that ended stays until the next host removes its session's folder (one per program that
  changed the project, not per run that only read).
- One computer: a program on a computer without a name (macOS) cannot tell a session file of another such computer
  from its own; it connects to its own 127.0.0.1, where only a holder of the key is believed.

**Built (3.26 PR 5d).** An editor that opens a folder on a share (a `\\server\share` path, a mapped drive, a network
mount on Linux) claims the `.session/<n>.json` lease instead of `.lock`: the first hosts and writes its address and
key there, with a heartbeat renewed by a thread of its own; the next ones join it over the network with the requests
of one computer ([below](#several-programs-on-one-computer)), sealed. A program that would take `.lock` joins a host
that holds the lease, and one that would claim the lease joins a program that holds `.lock`. The host puts every
transaction on the share before it publishes or confirms it and checks the lease before and after. A host that
closes hands over at once; a guest, or the next program that opens the folder, takes over once the heartbeat is
older than the lease, replays the old host's journal up to its last complete line and records that point
(`journal/<client>-<session>.cut`): lines the old host writes later are never read. The old host, once it notices,
answers its guests nothing (they take their transactions to the new host), closes its listener and follows the new
host by itself, sending it the steps it journaled after that point, or, when there is none, all those the files lack.
A new host that cannot read the old host's journal or record that point does not host; the record stays when the
old host's journal goes, since the share is not trusted to show whether its program still runs. Without the lease
nothing fences a write, so an editor that can neither host nor join the folder (the share fails for a moment)
writes nothing to it and tries again every 2 seconds; a check of the lease that fails for a moment answers a guest
nothing, so it sends its edit again instead of losing it. The session file names the lease of its host, which
every program waits for. A guest waits seconds, not minutes, for a host whose computer went without a word (no
reset comes over a network), and a closing window at most 5 seconds; a machine without the key holds at most 4
connections of the host in the handshake, 2 of them going. Left for later: the guests that cannot reach the
host opening read-only, the permanent owner, the check-out, an MCP server or command line run that hosts a share,
and the tests of 5.11 on Windows Server, Samba and a NAS.

**When guests cannot reach the host,** for example behind a firewall, they open the project read-only and are told
why. A user who works alone can also check the project out: the project is locked for others, edited in a local
working copy at local speed, and written back to the share as one complete replacement on closing. The check-out is
a lease like a host's, so a laptop that crashes while it holds one locks the others out only until the lease expires.

**Cloud-synced folders** (OneDrive, Dropbox, Google Drive) cannot create a file exclusively across computers and copy files late,
so they serve one user at a time; the editor warns when a project in such a folder is opened for a shared session
([storage.md](storage.md#interchange)).

## Several programs on one computer

Two programs may open the same project folder on one computer: the editor and an AI agent through the command line
or MCP, two editor windows of different installs, or two tabs of the web editor. The same rule as on a share applies,
with the same protocol over a local connection, so there is always one writer:

- **The first program to open the project is its host.** It holds `.lock` with an exclusive lock of the operating
  system (on a local disk only; on a network share the `.session/` lease is the only guard) and writes its session
  file with a local address. In the browser the first tab is the host and
  holds the project's OPFS files.
- **The next program joins as a client.** It reads `.session` and sends its operations to the host, which puts them
  in order and writes them; it never writes the files. A command line run that finds a host does the same, so an
  agent's edits appear in the open editor at once. Browser tabs reach the host tab through a channel of the browser.
- **Handing over.** When the host closes, a connected client takes over writing, as on a share; when the host
  crashes, its lock ends with it and the next program takes over and replays the journal.
- Before item [5.14](../roadmap/phase-5-co-authoring.md#5-14) brings live agents, a client that cannot join opens the
  project read-only and says why.

## Working sections and subprojects

Resolves [AG-21](../roadmap/decisions.md#d-ag21). As in EPLAN, a project is divided into working sections by filter schemes ([E-01-140](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/01-project.md)); a subproject is the part of a project one person works on ([E-01-131](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/01-project.md)).

- **Working section.** A saved filter: a view definition with a root kind and a filter, stored in the project ([views](queries.md#views)). It holds no list of members; the filter is evaluated on the objects. Any structure identifier or property can be a criterion (trade included), and a section with an empty filter is allowed. The section table shows, per section, whether it overlaps another, its editors and who holds it ([E-01-143](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/01-project.md)); overlap is a query over two filters.
- **Edit rights.** A grant is (operation kind, section) for a user or role. The host checks an operation against it when it puts the operation in order: an operation is allowed if every object it touches is in a section the grant names. The check reads the object's state before and after the operation, so an edit cannot move an object out of the section's reach unseen. A refused operation is rejected with the reason, as other rejections.
- **Export scope.** An export, a report or a backup may be limited to a section; the same filter selects the objects.
- **Subproject.** A branch limited to a section ([branches](operations.md#operations-and-history)): the objects the filter selects at the time of the branch, written to a file and handed to one person. Only those objects are editable in it; objects outside are read-only context. It merges back like any branch; the merge refuses an operation that touches an object outside the section and reports it. While the subproject is out, the section is marked as held by it (locked by, [E-01-143](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/01-project.md)) and the host rejects edits to its objects from the main project, unless the project administrator releases it.

## Mark-up and review

People who do not edit the project, on the shop floor, at the customer or on site, mark up the drawings of the
latest project rather than a printout:

- **On the server.** A team server, or the project server today, serves a viewer of the latest state of each project
  in the browser, on a computer, a tablet or a phone. It shows pages, the 3D view and reports, and every change is
  visible as soon as it is made.
- **Mark-ups** are comments, redlines, text, highlights, stamps and photos, placed on a page, on an object or in 3D.
  They are objects of their own on a review layer: they are saved as operations, with their author and time, but
  never change the engineering data.
- **Tied to objects.** A mark-up on a device or a wire stays with it when the page is rearranged, and shows the
  revision it was made on.
- **Worked off in the editor:** engineers see the mark-ups live, answer them, accept them as a change, or reject
  them; the state of each one is kept and listed in the review overview.
- **Rights:** viewers can be given the right to mark up only, per project, without the right to edit.
- **Offline:** a tablet can take a project with it and make mark-ups without a connection; they are sent when it is
  back online.
