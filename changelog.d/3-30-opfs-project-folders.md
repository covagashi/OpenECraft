- **Project folders in the web editor:** *File › Open* of a project folder (`.oecproj`) in the
  browser asks for its folder, keeps a copy of it in the browser's private file system (OPFS)
  and opens it there: it is saved on every change and its operation journal is written, as on
  the desktop. The project shows as saved once the browser has written the change (the status
  bar says *Saving…* until then), and *File › Save* downloads nothing for it.
  *File › Open project* lists the folders kept, to open them again; a folder another tab of
  the browser edits opens read only, and its project data cannot be changed there. The folder on
  the computer stays as it is; a copy kept in the browser can be removed from the list.
