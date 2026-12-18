# Videos of OpenECraft

How the videos of the YouTube channel [@OpenECraft](https://www.youtube.com/@OpenECraft)
are made: a headless Edge shows the web editor, a script works in it with real mouse
and key events, the browser sends what it draws, and a second page encodes the frames
with the narration as the sound track. Needs Edge, Node and Python; no ffmpeg.

## Files

| File | What it is |
| --- | --- |
| `record.mjs` | Recorder of a tutorial (16:9): browser, mouse and keys, the narration, the encoding |
| `video-<name>.mjs` | A tutorial: its steps (`play`), each said with one text, and what it sets up before the camera starts (`prepare`). `first-circuit` draws the first example project, `self-holding-relay` the second; `star-delta`, `conveyor`, `press` and `pump-station` walk through the third to the sixth and run them in the simulation; `ai-symbol` shows an AI agent making the symbol of a part |
| `narration.json`, `self-holding-relay.json`, `star-delta.json`, `conveyor.json`, `press.json`, `pump-station.json`, `ai-symbol.json` | The texts of the tutorials, one per step (`narration.json`: "first circuit") |
| `walk.mjs` | What the videos that walk through an example share: the places of the window, the views of a page (`near`), a pointer that keeps time with the text of its step (`point`) and a step that waits for what the simulation shows (`shows`); the Shorts of the simulation use it too |
| `ai-symbol/` | The session of the agent of `ai-symbol`: `symbols.py` (the symbol definitions, from the data sheet of the part), `session.py` (sends the tool calls to `openecraft-cli mcp` and writes the project, its page and `transcript.json` into `session/`), `replay.html` (shows the transcript in the video) |
| `make_short.py` | Writes `short.mjs`: the head of `record.mjs` with the engine of the Shorts |
| `short.mjs` | Recorder of a Short (1080 × 1920); generated, do not edit |
| `scene-<name>.mjs` | A Short: what happens before the camera starts (`prepare`), its steps (`play`), the views of the window (`views`), what is cut out and where it goes (`PARTS`), captions (`CAPTIONS`), a marked row (`MARKS`) |
| `<name>.json` | The texts of a Short |
| `tts_edge.py` | Speaks a text file into `audio/` or `audio-<name>/` (MP3 and `lengths.json`) |
| `explore.mjs` | A headless Edge with the editor to drive by hand, for finding the positions the steps click at |
| `frames.mjs` | Pictures of a recorded video at given seconds, for looking at a take |

The videos, the sound files, `short.mjs`, the screenshots and the profile folders of
the browser are not kept in the repository (`.gitignore`): every one of them is made
again by the steps below. All commands are run in `website/video/`.

## A new video, step by step

1. Serve the web editor: `trunk serve --config openecraft/Trunk.toml --release --port 8083 --dist target/dist-release`
   (the launch configuration `web-release`). A change of the branch rebuilds it, which
   takes a quarter of an hour.
   A video about the released version is recorded against the public editor,
   `https://editor.openecraft.org/`, in the same commands: it then shows what viewers get.
2. Write the texts (`<name>.json`, one entry per step; "Open E Craft" is spoken right).
3. Speak them: `python tts_edge.py en-US-AndrewNeural <name>`. It needs the package
   `edge-tts` (`pip install edge-tts` in an environment of Python 3.12) and sends the
   texts to Microsoft's speech service.
4. Write the steps: for a tutorial a `video-<name>.mjs` (`say("name", async () => { … })`),
   for a Short a `scene-<name>.mjs`, then `python make_short.py`.
5. Record, **from PowerShell** (headless Edge does not start from Git Bash), into a
   folder that exists:
   - tutorial: `node --max-old-space-size=6000 record.mjs http://localhost:8083/ <folder> record 1.5 <name>`
     (1920 × 1080; without a name "first circuit")
   - Short: `node --max-old-space-size=6000 short.mjs http://localhost:8083/ <folder> record 2 <name>`
   - `check` instead of `record` runs the steps without encoding and writes screenshots;
     `fast` is a check that does not wait for the texts of a tutorial to be said. The log
     has the seconds each step took beside the length of its text.
6. Look at frames of the result at every step before it goes anywhere: a take can be
   wrong although the script ran through. `node frames.mjs <video> <folder> <seconds> …`
   writes them; the seconds of the steps are in `cues.json` and in the log.
7. Upload in YouTube Studio (channel OpenECraft, not the personal one of the account).

## A video that shows more than the editor

`ai-symbol` is made for people new to AI assistants: it starts with three slides (what
the video shows, what an MCP server is, how an assistant is connected to the one of
OpenECraft, after `docs/launch/ai/README.md`: change them with it), then shows the
session of an AI agent and opens its result in the editor. All of it is one take of the
recorder:

- `prepare` of the video puts `ai-symbol/replay.html` over the editor as a frame, with
  the transcript of the session; the steps of the replay (`replay.run`) last as long as
  their texts. A video gets the page (`js`) and the protocol of the browser (`call`)
  from the recorder for this.
- The session is real: Claude made these calls over the MCP server when the video was
  made, and `python ai-symbol/session.py` sends them to the server once more, so the
  transcript and the project are those of the current version (needs
  `cargo build -p openecraft-cli`). The page says that it is a replay.
- *File › Open* of the web editor asks the browser for a file: the recorder answers for
  it (`Page.setInterceptFileChooserDialog`, `DOM.setFileInputFiles` on `#rfd-input`).
- What the agent read (the product page and the data sheet of the manufacturer) is not
  in the repository and not shown: the replay names the documents and the pages.

## A video that walks through an example

From the third example on, the projects are too large to be drawn in a video:
`star-delta`, `conveyor`, `press` and `pump-station` open the finished example from the start page, look at it
and run it in the simulation (`walk.mjs`).

- **The camera** is Ctrl and the mouse wheel on a fitted page: `near(FIT, at, steps)` is
  the view after `zoomAt(...at, steps)`, in mm of the page, and the same number back
  gives the fitted page again. No right drag, so the views are the same in every take.
  The view stays when another page is shown; `scroll` moves it with the wheel alone.
- **The pointer keeps time.** `point(view, places, until)` shows the places one after
  the other and is done when the text of the step is (`said(name)`), so a text that
  gets longer or shorter needs no new pauses.
- **The simulation** starts when its workspace opens and ends when it is left. The
  Timing diagram of the workspace takes a third of the page: `setup` closes it before
  the camera starts, and its command shows it as a window. A relay time of three
  seconds is too short to say anything in: *Pause* holds it.
- **The time of the simulation is not the time of the video.** The editor moves the
  simulation on with every frame it draws, a tenth of a second at most: in the
  recorder a second of the simulation takes between one and a half and two seconds,
  and twice that at *Simulation speed* 1/2. A step that is to go on when a timer has
  run out or a part has arrived waits for the colour of it: `shows(name, place, colour)`
  of `walk.mjs` looks at the window around a place (`count` of the recorders) until
  a coil is orange or a state in the device table green, and the log says how long
  that took. What starts the wait is clicked late enough in the step before, so that
  it ends while its text is said (`scene-plc.mjs`).
- **The pointer reads values.** In the simulation a symbol or a wire under the pointer
  shows its voltage, current and power in a box that covers what is beside it: the
  pointer waits beside a symbol unless the box is what the step shows
  (`scene-meter.mjs`), and `shows` looks at a place the box does not cover.
- **An example below the edge of the start page**: `openExample(api, level)` of `walk.mjs`
  drags the bar of the list and clicks the title (the wheel does not move that list). A
  new example, or a longer description, moves those below it (`EXAMPLES`).
- **A push button that stays pressed** is a click with the Shift key (`shiftClick`); a
  plain click presses it for a moment only.
- **A short row of page tabs.** Every page opened adds a tab, and a row longer than the
  pane moves the fitted page to the right (editor 0.1.6, fixed after it), so clicks land beside their
  symbols. `video-pump-station.mjs` closes the tab in front before it opens the next page
  (`turn`), with the ribbon: Ctrl+W closes the tab of the browser.
- **The panes of a workspace** are its own: the Messages pane is closed in each
  workspace a video shows (`prepare` of `video-conveyor.mjs`).

## What the steps are written in

All positions are pixels of the editor in a window of 1280 × 720, whatever the size of
the video: the recorder makes the window larger and sets *View › UI scale* to match
(1.5 for 1920 × 1080, 2 for the Shorts), so the layout stays. A point of a schematic
page in mm is `P(x, y)` of the video or scene, after its view was set by *Fit page*,
*Zoom in* and the right drag of the script.

To find positions, drive the editor by hand first: `explore.mjs` keeps a headless
Edge open and takes commands over HTTP (click, type, screenshot; its head says how).
The status bar of a screenshot shows the coordinates of the pointer on the page.

## What went wrong before, so it does not again

- **One frame a second.** A headless browser takes a page for hidden after a while and
  draws it once a second. The recorders bring the page to the front every second.
- **Frames cut off.** The window of a headless Edge keeps 30 × 129 pixels for itself
  (`FRAME`). The recorders stop when a frame is not the size of the video.
- **Larger text.** A device scale factor does not work with the editor's canvas; the
  UI scale of the editor does.
- **Lost clicks at twice the size.** The editor takes long for a frame at 2560 × 1440,
  and a click or key that is over within one is lost now and then. The Shorts use
  slower clicks; steps before the camera starts are the least reliable, so a scene
  should use the demo or an example project as it opens instead of drawing one.
- **A page is drawn whole only from its second visit**, and its first picture after a
  tab change is stale until the pointer moves.
- **Picture behind the sound.** The encoder leaves out frames that are late.
- **The parts list beside the drawing** does not exist in the editor: *Dock* puts the
  reports into a tab over the page. A Short shows both by cutting each out while its
  tab is in front.
- **No Messages pane.** The recorders close it before a take, so the page has room.
  A scene that shows it gets it back with *View › Reset pane layout* (`scene-checks.mjs`).
- **The ribbon changes.** The recorders click at fixed places, so a command added to a
  tab moves the ones after it: *UI scale*, which every take needs, moved when the View
  tab got its windows, again with its workspaces, and into the menu *Appearance* with
  0.1.6. The menu of a pane (`…`, *Close*) opens upwards when there is no room below. Run `check` first and look at its
  screenshots: a window twice as large with texts of the usual size is a take whose
  click on *UI scale* missed (`record.mjs`, "the UI scale of the editor").
- **A turned symbol stays turned.** R turns the symbol being placed, and devices picked
  after it keep the rotation (a symbol picked from the Insert center starts unturned):
  the tutorial of the relay turns the circuit breaker back with one more R.
- **A rail must end somewhere.** A wire that ends in empty space is a warning of the
  project check unless it ends near the edge of the sheet; the rails of a video that
  shows only a part of the sheet end at the last current path.
- **Contacts of a relay** come with the designations of its parts when they are
  picked from *Unplaced* of the Insert center (search for the tag); the list gets
  shorter with every contact placed, so the next one is at the same place.
- **The wheel moves the page**, Ctrl and the wheel zoom at the pointer, strongly: a
  close look is many small steps (`zoomAt`), and the same number back gives the view
  before, so `P` holds again. The 3D view does the same: the wheel alone moves the
  cabinet, `zoomAt` brings it nearer.
- **A wire under the pointer lights up** from end to end: where the pointer rests
  between two clicks, there is no wire (`REST` of `scene-find.mjs`).
- **Upright things side by side.** A current path and a mounting plate are both taller
  than wide: cut out as two strips one above the other they stay small. `scene-find.mjs`
  shows them beside each other, as *Page beside the 3D view* has them in the window.
- **A check run of a Short shows only its first and last picture.** A scene can write
  one after each step (`look` of `scene-find.mjs`), to see whether every click arrived.
- **The view of the recorder is not the one of `explore.mjs`.** The right drag that
  moves the page ends a few pixels elsewhere in the recorder, at 1.5 other than at 2,
  and a click more than half a grid step off lands on the next grid point. Take `P`
  of a video or scene from a screenshot of its `check` run (where a rail and a current
  path are), not from the exploring browser.
- **Steps take longer than their numbers say.** At the size of a video a pointer move
  or a key takes about one and a half times its pause. Compare the seconds of the
  steps in the log with the lengths of their texts (`lengths.json`) and shorten the
  pauses, or say more, where a step runs on in silence.
- **A part keeps its last picture** while another view is in front. A menu or a search
  that closes with the click stays in the Short that way: it is a view of its own, and
  the click is the way to the next view (`scene-search.mjs`, `scene-theme.mjs`). A part
  whose view was never in front is not drawn, so it comes into the picture with its
  view (the page of `scene-mounting.mjs`).
- **The recorder moves the pointer** 3 to the right and 30 down once a view is in
  front, for a first picture of it: a view that ends on a menu entry aims that much
  beside it, or the entry below lights up (`scene-theme.mjs`).
- **Turning a 3D view** goes around its middle: a double click on a thing (`twice`) puts
  it there and comes nearer, so it stays in the picture (`scene-house.mjs`). The drag has
  to begin in the view, not in the Messages pane below it.
- **Fit page depends on the pane.** In the wide page pane of the window as it opens
  the page is fitted at 42 %, beside the 3D view at 30 %: the same number of *Zoom in*
  gives another size, and the pan after it another place.
- **The start page is a backstage.** The editor opens with it and without a project,
  so there is no Messages pane to close: the recorders open a new project, close the
  pane and bring the start page back with *File*. It then has no ribbon above it, and
  the examples are 71 pixels higher than on the first start page.
- **A pointer move took as long as the editor needed.** At the size of a video a frame
  of the start page takes 80 ms, and a move of 50 steps four seconds instead of one.
  `move` of `record.mjs` now goes by the clock and takes fewer steps on a slow page.
- **A part that comes later.** A message of the status bar is not there when the
  video begins, and its place shows something else until then: `scene-fault.mjs` gives
  the part a view of its own that changes nothing in the window and brings it to the
  front once (`show`), when the message is there. The part keeps that picture.
- **The right mouse button** is a `drag` with the button "right" that ends where it
  began (`scene-fault.mjs`).
- **One take at a time.** A recorder deletes the profile folder of its browser when it
  starts: a second one of the same kind ends the take of the first, or fails because
  a headless Edge of the take before is still there (`EPERM`; the recorders try for a
  while). Before a take, no
  `node short.mjs` and no Edge with `edge-profile-short` in its command line is left.
- **Scenes from before the start page** (those whose `prepare` opens no example)
  were written for an editor that opened with the demo project: to record one of
  them again, its `prepare` first opens the fourth example from the start page, as
  the scenes of the simulation do (`scene-plc.mjs`).
- **Seeking** in the recorded file needs a player that reads it whole; YouTube
  encodes it again.

## YouTube

- Channel: `https://www.youtube.com/@OpenECraft`, id `UCyqRmnEuKZZSQcZ8HSqmewA`;
  playlist of the walkthroughs: "OpenECraft example projects".
- A vertical video of up to three minutes becomes a Short by itself; `#shorts` in the
  title helps.
- Every video: "not made for kids", links to the web editor, the website and the
  source code, and the line that the narration is a synthetic voice. No mention of
  other products in titles and descriptions.
- Custom thumbnails and clickable links need the one-time verification of the channel.
- A description must not hold angled brackets: "View > Wire colours" is refused, and
  the upload does not get past its first step.
- Several Shorts are scheduled, one a day: *Schedule* in the last step of the upload
  takes the date and the time as text ("Dec 1, 2026", "5:00 PM").
- The circuit simulation came with version 0.1.5: a video that shows a function the
  public web editor does not have yet says so in its description.
- The website lists the videos by itself (`installer/docker/website-videos.sh`).
