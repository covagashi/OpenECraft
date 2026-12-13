- **Project folders on a network share:** the first editor that opens a project folder on a
  network share (a `\\server\share` path, a mapped drive or a network mount on Linux) hosts it,
  and the editors that open it next join it over the network instead of writing its files beside
  it. The connection is checked with a key that only who can read the share can read, and every
  change is on the share before the others see it. When the hosting editor closes, another takes
  over at once; when its computer stops answering, the next one takes over after two minutes. An
  editor that wakes up after that writes nothing more: it follows the new host and sends it the
  changes it made meanwhile, and so do the editors that followed it. A program that opens the
  folder as one on its own computer joins the host on the share instead of writing beside it. An
  editor that can neither host the folder nor reach its host (the share fails for a moment)
  writes nothing to it, says so and tries again every two seconds.
