- **Project folders written in batches:** an edit of a project folder goes to its operation
  journal at once and to the project files a moment later: after 2 seconds without an edit,
  after at most 10 seconds of editing, and at once on Save, when the project is closed or
  another one is opened. Only the files of the pages that changed are written, all of them
  as one step that a crash cannot leave half done (it is finished when the folder is next
  opened), and a file held for a moment by a virus scanner or sync tool is tried again.
