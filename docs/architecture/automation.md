# Agents and automation

How AI agents and scripts create and change projects, with or without the editor.

OpenECraft is designed for AI agents as much as for people. Whatever an agent uses to reach it, now or later, it gets
the same powers as the editor.

- **One command registry for every front end.** Every function of the editor is a command of a plugin; the Rust API,
  the command line, the MCP server and any future protocol take their commands from the same registry, so nothing is
  available only in the editor. Every command can also be reached without hover or a right-click (from the ribbon,
  a pane or a selection's command list), so a touch interface (item [6.16](../roadmap/phase-6-beyond.md#6-16)) offers
  the same commands.
- **Without the editor.** The engine runs headless: an agent creates, opens, changes, checks and exports projects
  through the command line, MCP or the API without the editor ever starting.
- **Through the files.** The project folder is readable: library items are JSON files with a published schema per
  kind, and the project's own files have a published schema too. An agent can write library files directly; the
  engine validates them and applies them as operations. While a project is open its files are changed only through
  operations; a change made to them from outside (a git pull, an agent editing a closed project) is validated when
  the engine reads it, and refused with the place of the error, so the project is never left inconsistent.
- **Skills that work like the software.** So that an agent editing files never breaks anything, every release ships
  an agent skill set:
  - context files for every kind of file: what it holds, its schema, its rules, the item numbering and examples;
  - scripts that validate a file and write it in the canonical form (fixed key order). Files carry no hash,
    revision or date; those come from `history/`, where the engine records the change when it reads the edited
    file ([storage.md](storage.md#storage)). They run the engine's own code through the command line, so a file a script
    accepts is a file the editor accepts;
  - the steps an agent follows: read the context, edit, run the validation, and only then hand the file over.
  CI runs every script against the engine and every example in the context files, so the skills cannot drift from
  the software.
- **Side by side with people.** When a project is open in the editor, the editor hosts a session, as on a network
  share, and the command line or MCP server of an agent joins it as a guest instead of opening the files a second
  time. Agent and person then work in the same project at the same time without taking focus from each other: the
  agent's edits appear live, its selection is shown as presence, and either can undo its own work. When the editor
  is not open, the agent's process is the host, and an editor that opens the project joins it. On a team server,
  editor and agent both join the server.
- **Its own identity.** Every agent gets its own client number and appears as itself in the history, the audit
  views and presence; rights can be set per agent, for example read-only or branches only.
- **Safe ways to work:** a dry run that previews an agent's operations as a diff, branches that people review and
  merge, and batches that change much at once and recompute once (section
  [Operations and history](operations.md#operations-and-history)).

## Operation events

Resolves [AG-28](coverage.md#ag-28-api-surface-events-extension-points-stored-scripts).

Anything that must react to a change, a plugin, an agent, a guest editor or a cache, subscribes to **events**. An event
is derived from the operation log, so there is no second source of truth.

| Field | Content |
| --- | --- |
| Sequence | The log sequence number of the committed group; events are ordered by it |
| Origin | Client, front end and command ([operations.md](operations.md#operations-and-history)); the event that triggered it, if any |
| Changes | Per (kind of change, object kind): object IDs and property IDs. Never values; a subscriber reads them from the snapshot at that sequence number |

- **Subscribe by filter:** kind of change (created, changed, moved, deleted), object kind, property IDs, an object
  set (a query as in [queries.md](queries.md#checks) scopes), client or front end. A subscriber never gets its own
  operations unless it asks.
- **After the commit,** never inside the writer thread or the transaction: an event is delivered when the group is
  stored, coalesced per transaction or batch, so a batch of 10,000 changes is one event with 10,000 IDs
  ([E-01-182](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/01-project.md), [E-24-038](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/24-automation.md)).
- **Before removal** ([E-24-038](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/24-automation.md)): a plugin, in-process or external ([2.47](../roadmap/phase-2-object-model.md#2-47)), may register a check that runs
  when an operation that deletes objects is applied, and may reject it with a message, in the same place as the
  protection check ([properties.md](properties.md#validation-and-protection)). It sees the group, not a partly applied
  state, and has the same step budget as a format.
- **Delivery.** In-process plugins get a callback on the job pool. Guests and agents send `Subscribe` and receive
  `Event` messages in the session protocol ([collaboration.md](collaboration.md)); MCP shows them as updated
  resources. An external plugin is a process started per request ([plugins.md](../plugins.md#external-plugins)), so
  its events are batched into an `events` request: the host starts the process when a matching event has been waiting
  for the plugin's interval (declared in `describe`, at least one second).
- **No loops.** An operation made by a handler carries the event that caused it; a chain deeper than eight is stopped
  and logged. Delivery is at least once and ordered; a subscriber that was away asks for the events since its last
  sequence number, which the log answers.

## Extension points

Every kind of extension is a registry entry of a plugin ([plugins.md](../plugins.md)) with a protocol and a version.
Front ends take them from the registry and never special-case a built-in one.

| Extension point | Exists | What a plugin gives | Protocol |
| --- | --- | --- | --- |
| Command | Yes | Name, typed parameters, effect; optional place in the ribbon or a navigator menu; optional `when`, a format expression over the selection and the user's rights that says whether it is enabled and checked ([E-24-156](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/24-automation.md), [E-24-052](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/24-automation.md), [E-23-120](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/23-ui.md)) | `describe`, `run` |
| Check | Yes | Findings with keys and the local or global flag ([queries.md](queries.md#checks)) | `describe`, `check` |
| Report | Yes | Report definition or a summary a format cannot express | `describe`, `report` |
| Exporter | Yes | A file from an object set and an export profile | `describe`, `export` |
| Importer | Yes | Proposed operations from a file with an import scheme ([storage.md](storage.md#interchange)); the converter pair of [E-24-158](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/24-automation.md) is an importer and an exporter | `describe`, `import` |
| Event subscription | New | Filter and interval | `events` |
| Function | New | A pure, costed function of the format language ([properties.md](properties.md#block-properties-and-formats)) | `describe`, `call` |
| Property editor | New | A declarative form (fields, choices, validation) for one property in the editor; a graphical editor is not available to external processes ([E-24-092](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/24b-actions.md)) | `describe` |
| View | New | A view definition, ribbon tab or pane contributed as library items ([queries.md](queries.md#views)) | `describe` |
| Operation kind | New ([2.47](../roadmap/phase-2-object-model.md#2-47)) | Operations of the plugin's own kinds with their inverse for undo and redo, and their merge and conflict rules | `describe`, `apply`, `invert`, `merge` |

Plugins have the powers of built-in features ([D-R6](../roadmap/decisions.md#d-r6)): their own operation and record
kinds, undo and redo, merge rules and every hook, in-process and external alike. Until item 2.47 is merged, the engine
records what a plugin's command changes as typed operations ([P-3](../roadmap/decisions.md#p-3)), so undo, history
and sharing already work, with the built-in merge rules.

**Versions.** `api` in `plugin.json` is the lowest API version the plugin needs; the host advertises its version and
its extension points, as it advertises `project_features` today. Adding an optional field, method or extension point
is compatible and does not change `API_VERSION`; a plugin that declares an extension point the host does not know is
loaded with that part off and a message. A change that breaks a protocol raises `API_VERSION`, and the rules of
[versions.md](versions.md#schema-evolution-and-versions) apply to the library items a plugin ships. `docs/plugins.md`
is updated with every change, and the new `events`, `call` and `when` items need their entries there when built.

## Stored scripts

A **script** is a library item (`scripts/`): a sequence of registered commands run as one batch
([E-24-001](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/24-automation.md), [E-24-004](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/24-automation.md)).

- **Content.** Typed parameters (the kinds of `openecraft_api::params`); steps, each a command name and its
  parameters as literals or format expressions over the script's parameters and earlier results; `if` on a format
  expression; `for_each` over an object set (always bounded by the project).
- **Registered as a command.** Saving a valid script adds `script.<key>` to the registry, so the ribbon, the command
  line and MCP get it with its parameters and help, with no front-end code. Validation at save checks that every
  command exists, parameters fit and expressions compile.
- **Runs as one batch:** one recompute, one undo step, a dry-run diff on request, the rights of the invoker (a script
  can call only commands that user may call), and the author field of its operations names the script.
- **Where it lives:** the user's profile, the project (travels with it) or a master library, at the override levels of
  [properties.md](properties.md#property-definitions); schemes of automated actions of a user are the user-level ones.
- **Code in a script runs only in the sandbox of code mode.** A script is either a list of steps (above) or a
  program saved from [code mode](#code-mode), which runs in its sandbox with the same limits. Programs that need
  more than the commands ([E-24-013](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/24-automation.md)), such as files,
  the network or a library of their own, are external or WASM plugins; a script may call their commands.

## Code mode

Agents work better when they write a short program that calls many commands than when they call one tool at a time
(programmatic tool calling, "code mode"): the project data stays in the engine, and only the result goes back to the
model. Code mode builds this on the command registry, so it adds no second API.

- **One tool, `run_code`,** for the command line, MCP, the editor's assistant and the editor's script pane. It takes a
  JavaScript program and returns its result and the changes it made. The ordinary tools stay for single actions and
  for clients without code.
- **A typed API generated from the registry.** Every command is a function (`project.setTerminal({strip, number,
  points})`) with its help text as a doc comment and its parameters typed from `openecraft_api::params`: kinds,
  allowed values, ranges and defaults, taken from the enums and the schema registry (2.6), never typed by hand.
  `find_tools` and `describe_tool` return these signatures, so an agent reads only the ones its task needs.
- **A sandbox inside the engine.** A JavaScript engine written in Rust that also builds for the browser (one engine;
  which one is the first decision of the item). The program sees only the commands: no files, no network, no clock
  beyond the job. A step budget, a memory limit and the job's cancel stop it ([Speed](speed.md#editing-speed)).
- **One batch.** The whole program is one batch ([2.18](../roadmap/phase-2-object-model.md#2-18)): one recompute,
  one undo step, the author field naming the program. On request it runs as a **dry run** and returns the diff as a
  proposal to accept, like an import.
- **Rights per command.** Each command inside the program is checked as if it were called alone: the invoker's
  rights, the tool allowlist of the MCP server, and later the rights per operation ([4.11](../roadmap/phase-4-parity/README.md#4-11)).
  Code mode never widens what its caller may do.
- **From one run to company automation.** A program the user accepts can be saved as a stored script, registered as
  a command and shared through the library like any other script.

EPLAN's scripting runs C# inside the program with the rights of the program
([E-24-013](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/24-automation.md)). Here a program
uses exactly the commands its caller may use, is one undo step, can be previewed first, and runs the same in the
editor, the command line, MCP and the browser.
