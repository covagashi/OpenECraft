# OpenECraft target architecture

| | |
| --- | --- |
| **Status** | Proposal for discussion. Comments, questions and changes are welcome as GitHub issues or pull requests against the files of this folder |
| **Scope** | The storage and software architecture OpenECraft is moving to; what is built when is in the [roadmap](../roadmap/README.md) |
| **Open points** | In [decisions.md](../roadmap/decisions.md) and the [questions waiting for the maintainer](../roadmap/decisions.md#questions-waiting-for-the-maintainer); [open-questions.md](open-questions.md) keeps the questions already decided |

The storage and software architecture the platform items of the [roadmap](../roadmap/README.md) build, split by topic so that a task reads only the file it needs. How EPLAN structures
the same things is collected in [eplan-reference/structure.md](https://github.com/Wildness7471/OpenECraft/blob/docs/eplan-reference/docs/eplan-reference/structure.md); this folder holds only OpenECraft's design.

## Principles

| Principle | Meaning |
| --- | --- |
| AI first | Everything people can do, agents can do: through the API, the command line, MCP and the files, with or without the editor open, and side by side with people |
| Local-first | Everything works on one computer, offline; a server adds sharing, not speed |
| One engine | The same Rust engine runs natively, in the browser and on the server |
| EPLAN's behaviour, better storage | Users work as in EPLAN; hidden IDs, operations and readable files sit below |
| Everything is an operation | Every change, from any front end, is a typed, versioned and logged operation |
| IDs, not strings | Every object has a hidden, permanent ID; names are editable values |
| Readable files | Library items are one JSON file each; the project is a folder people can look into |
| Compute only what changed | Every derived value is an incremental, cached query |
| The UI thread only draws | Analysis, routing, exports and plugins run as background jobs |
| Forward only | Versions only move forward; old files are upgraded |
| Measured | Speed budgets are enforced by the benchmark gate of the merge train |
| Clean room | EPLAN informs concepts only ([CONTRIBUTING.md](../../CONTRIBUTING.md)) |

Not planned: CRDTs (a host or server orders edits), a database as the project store ([ADR 0015](../adr/0015-json-project-store.md)), and instant
whole-project studies (they run as background jobs).

The target has three layers. Front ends send **operations** to the engine. The engine applies them to the **object
store**, recomputes only what they affect and sends the results back. Everything is saved through one **storage**
interface.

```text
 Front ends   editor (desktop / web) · CLI · MCP agents · plugins · server clients
                  │ operations                                          ▲ results
                  ▼                                                     │
 Engine       operation log ──► object store ──► incremental queries ──► jobs
                                (IDs, snapshots)  (recompute changes)    (threads or server)
                  │
                  ▼
 Storage      ProjectStore: project folder of JSON files · operation journal · results cache · .oecz
```

## Map of the files

| File | Holds |
| --- | --- |
| [rationale.md](rationale.md) | Where the design follows EPLAN and where it changes it |
| [object-model.md](object-model.md) | Names, devices, main functions, manual order |
| [domain-model.md](domain-model.md) | The kinds of object: functions, placements, connection points, devices, cables, PLC, planning, pages |
| [ids-and-names.md](ids-and-names.md) | Hidden IDs, item numbers, numbering schemes |
| [standards.md](standards.md) | Standards lists, structure identifiers |
| [properties.md](properties.md) | Property definitions, block properties, arrangements |
| [operations.md](operations.md) | Operations, undo, history |
| [storage.md](storage.md) | Project folder, JSON files, library items, backups |
| [drawing-output.md](drawing-output.md) | Revision marking, layers, plot styles, graphic objects after IFCCAD |
| [layout-3d.md](layout-3d.md) | 3D layout space: placements, mounting features, constraints, patterns, derived drilling and NC data |
| [configuration.md](configuration.md) | Rule-based configuration: component classes, instances, generation with provenance |
| [harness.md](harness.md) | Harness and cable design: units, 3D topology, bundle routing, nailboards, library parts, reports, exchange |
| [queries.md](queries.md) | Incremental queries, block property evaluation, reports |
| [speed.md](speed.md) | Speed budgets |
| [windows.md](windows.md) | Windows and workspaces |
| [ui.md](ui.md) | The user interface: what it keeps from EPLAN and what it changes, the visual system, rules for UI changes |
| [collaboration.md](collaboration.md) | Co-authoring, network share, mark-up |
| [automation.md](automation.md) | AI agents and scripts |
| [versions.md](versions.md) | Schema evolution and versions |
| [coverage.md](coverage.md) | The gaps against EPLAN (AG-01 to AG-28) and where each is resolved |
| [open-questions.md](open-questions.md) | Questions already decided, with their answers |

## Where to start

Read the principles, then the file of your task. The crate document [../architecture.md](../architecture.md) describes today's code.
