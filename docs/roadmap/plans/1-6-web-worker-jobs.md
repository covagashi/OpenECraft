# Plan 1.6: Jobs in a worker of the web page

Roadmap item [1.6](../phase-1-speed.md#1-6) (WASM threads and cancellable jobs in the browser, on the jobs API of
[2.5](../phase-2-object-model.md#2-5); needs [1.3](../phase-1-speed.md#1-3)). Budgets:
[speed.md](../../architecture/speed.md). Cited code is `master` at `8f38e46cb`.

## Goal and done-when

The web editor runs the checks of the project beside the page, so that input stays answered while they run, and Cancel
stops them at once.

Done when (roadmap): the web editor runs a check in a worker without blocking input, and cancelling it stops it within
100 ms.

## Current state (`master`)

- **Jobs (2.5)** `crates/openecraft-jobs/src/engine.rs`: a `Runner` takes a `Box<dyn FnOnce() + Send>` and runs it
  where the front end says; `Ctx::cancelled` stops a job at its next check. The editor's runner
  (`openecraft-canvas/src/jobs.rs`) spawns through `openecraft_ui::io::background`, which in the browser runs the work at
  once on the page's only thread.
- **Checks beside the window (1.3)** `crates/openecraft-session/src/session.rs`: with a runner (`Session::set_runner`,
  given by `App::checks_beside` only where `analysis::threads() >= 2`) `rebuild_beside` builds the structure on a worker
  thread and `check_beside` runs the checks there, cancelled by revision. In the browser there is no runner:
  `rebuild_here` builds the analysis and runs every check in the frame of the edit.
- **A worker of the page already exists:** `openecraft/worker.js` starts a second instance of the page's module (the
  `modulepreload` and wasm `preload` links trunk writes) and searches the 3D routing there
  (`openecraft_ui::io::RoutingWorker`, `#[wasm_bindgen] search_routing` in `openecraft/src/main.rs`; the session's side
  is `search_routing_elsewhere`, `routing_wanted`, `routing_asked`, `routing_found`). It needs no `SharedArrayBuffer`,
  no cross-origin isolation and no nightly compiler.

## Design

Stable Rust only: no WASM threads (they need nightly `-Z build-std` and a cross-origin isolated page for
`SharedArrayBuffer`). A Web Worker runs a second instance of the same module, as the routing worker does.

- **Why not the `Runner`:** a `Runner` hands a closure to its spawn function, and a closure cannot be posted to a
  worker. A job that runs in the worker is a **named kind with a text input and a text output** instead:
  `openecraft_jobs::remote::{Kind, run}` (platform-free, no dependencies) finds the kind by name and runs it, turning a
  panic into an error.
- **The check job** `crates/openecraft-session/src/worker.rs`: `KINDS` has the kind `check`. `check_input` writes the
  project as JSON (as the routing worker gets it), the language, the ids of the plugins switched off, the names of the
  checks the editor has and the 3D routing it searched (`QueryDb::routing_searched`, so that the worker does not search
  it again). `check` (in the worker) builds the plugins as the editor does (`worker::plugins`, which `App::new` uses
  too), refuses the job when its checks are not the editor's, analyses the project and runs the checks. `write_issues`
  and `read_issues` carry the issues with their message templates: a template is found again in the catalog, so that
  codes and fingerprints (accepted issues) stay as they are when the checks run here.
- **The session** `Session::check_elsewhere(on)`: without threads, `rebuild_here` (after an edit or a change of the
  language) and the build of a project being opened build the structure (the views read it) without the checks; the
  issues before stay, those that point at a place only while the pages, devices and wires are the same (`shape::of`),
  and the checks of the new revision are wanted. The front end sends `check_request` (a job number and the input) and
  hands the answer to `checks_found`, which shows the issues if they are of the analysis shown and ignores them
  otherwise. While the 3D routing is searched elsewhere (`routes_pending`, a search asked or awaited) the request waits
  for the analysis built with it, so that the worker does not search the routing too. `checks_lost` sends again a job
  the worker lost; `cancel_checks` drops the wanted and the sent job, and nothing is sent again until the next change,
  a change of the plugins or *Check again* in the status bar (`plugins_changed`). `issues_current()` tells whether the
  issues shown are of the analysis shown; while they are not, the counts of the status bar are marked and Check
  settings offers no accepted message for removal (`stale_accepted`).
  The request also waits while the project has writes not committed yet (a drag, a field being typed in), so that the
  worker checks the state the analysis was built of. A job that fails in the worker (a check that panicked, a project
  it cannot read, as JSON writes a number that is not finite as `null`) runs here once, and the next change goes to
  the worker again; only a trap starts the worker anew. A job the worker refuses (`worker::refused`: it lacks the kind
  or has other checks) runs here, and so do the checks of that project until another one is opened. `checking()` is true while the worker checks.
- **The worker** `openecraft_ui::io::JobWorker` (the only platform code, with `#[wasm_bindgen] run_job` in
  `openecraft/src/main.rs`): another instance of `worker.js`, so that stopping it leaves the routing worker alone. It
  is started by the first job and keeps its module from job to job, with the jobs sent and the answers by number. A job
  sent while another runs (of an earlier state) waits, a newer one in its place, so that typing does not load the
  module again for every key. The job running is never stopped for a newer one of the same project: each job builds the
  analysis anew, so on a large project with edits quicker than a check, a job stopped for every newer one would never
  end. Only when the job waiting is of another project (`Session::checks_of_another_project`) is the worker stopped at
  once and a new one, its module from the cache of the browser, runs the job waiting. **Cancel** terminates the worker (`Worker::terminate`), which stops the
  check at once whatever it is doing, so the 100 ms of the done-when hold without a cancel check inside the checks; the
  next job starts a new worker.
- **The editor** `App::check_elsewhere` runs each frame before `Session::refresh` (like `route_elsewhere`); the status
  bar shows Cancel beside *Checking the project* while the worker checks. A project in a pane of another project's
  window is checked here as before. The desktop keeps its threads: with a runner the worker is not used.

## Pull requests

1. **This PR:** the plan, `openecraft_jobs::remote`, the check job, the session protocol, `JobWorker`, `run_job`,
   `worker.js`, Cancel in the status bar.
2. Later PRs, one per point below.

## Left for later

- **The structure in the worker:** the analysis without the checks is still built on the page's thread after an edit
  (as `rebuild_here` does without a runner); building it in the worker too needs the analysis sent back or a view of it.
- **Serialising the project** for every job costs time on the page's thread in proportion to the project; sending only
  the changes (the operations of 2.3) to a worker that keeps the project is the next step.
- **An incremental `QueryDb` in the worker:** each job analyses the project from scratch; the worker keeps no `QueryDb`,
  so the incremental checks of 2.4 (only what an edit changed is checked again) are lost there, and on a large project
  the result of a check lags the edits by up to two checks. A worker that keeps the project and its queries between
  jobs, fed with the changes, brings them back.
- **Other kinds of job:** exports and imports of large files, reports, the 3D routing (moving `RoutingWorker` onto
  `JobWorker`).
- **Progress from the worker:** the worker posts progress messages that `JobWorker` hands to a `Progress` of the status
  bar.
- **A warm pool:** a stopped worker loads and compiles the module again; passing the compiled `WebAssembly.Module` to the
  new worker, or keeping a spare one, shortens that.
- **Measurement in the browser:** a test in a headless browser (`wasm-bindgen-test` or a Playwright script) that edits a
  2,000-page project, measures the frame times while the worker checks and the time from Cancel to the terminated
  worker. `cargo test` runs no browser: the unit tests cover the platform-free parts (the job kinds, the input and output
  of the check job, the issues read back, the session's protocol); the worker itself was only built (`trunk build`).
