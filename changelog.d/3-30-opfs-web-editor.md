- **The web editor saves to the browser's file system:** the project of the session is
  kept as a project folder in the browser's private file system (OPFS) instead of one
  packed copy in IndexedDB, so a save writes only the files that changed. A project an
  earlier version kept in IndexedDB moves there once, which the editor tells. A second
  tab of the editor starts with the project of the folder and, like a browser without
  that file system, keeps its saves in IndexedDB; the next start restores the copy changed
  last, and a folder the page could not read keeps its project. A page closed during a save
  keeps the project of before or the one saved, and the editor tells when the folder
  cannot be read or written.
