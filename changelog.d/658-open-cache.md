- **Project folders open faster the second time** ([#658](https://github.com/nilres/OpenECraft/issues/658)):
  after opening a project folder to edit it, or writing it whole (`save_project` of the
  command line, a conversion in place), the published builds (built with a build ID) keep
  the project they read in `.cache/` inside the folder. The next open takes the project
  from there when no file changed since, instead of reading and converting every file. A
  file changed by git, another program, another user or an edit in the editor is noticed,
  and the open reads only the changed files (see the entry of
  [#609](https://github.com/nilres/OpenECraft/issues/609)); a cache of another version or
  build, a copied or damaged cache are noticed too, and the files are read as before. An
  older format and a tool
  that only reads a folder (a comparison, a project template, a subproject, a conversion
  into another file) keep no cache. The cache can always be deleted, is ignored by git
  (`.cache/` holds a `.gitignore` of its own; no tracked file is changed for it), keeps a
  file per user, so users of a folder on a share do not write over each other's, removes
  the files of other users not written for 30 days, and never goes into an archive or
  backup. *Help › About OpenECraft* shows
  the build of the program (the commit for the published builds).
