- **Project folders open faster after a checkout or pull** ([#609](https://github.com/nilres/OpenECraft/issues/609)):
  when files of a project folder changed since its cache in `.cache/` was kept (a git
  checkout, pull or merge, another program, a change made in the editor), the open reads
  only the changed files and takes the rest from the cache, instead of reading every file:
  a changed page reads its page file, a changed drawing its graphics file, and a change of
  another file (the page order, a record, a structure row, a library item) reads all files
  but the pages. After a changed file of an older version, or one with merge markers,
  every file is read as before.
