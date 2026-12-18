- **The project folder cache is written beside the window** ([#609](https://github.com/nilres/OpenECraft/issues/609)):
  the editor reads a project folder and writes its cache in `.cache/` in the background, so
  that neither the open nor a change waits for a slow disk or share; it shows that it reads
  the folder until the project is there, and a project dropped onto the window meanwhile
  opens after it, while a project the start opens instead (File › Start, a link) stays; closing
  the window stops waiting for the read when it asks about unsaved changes. The cache now also follows the changes the editor writes to the folder (at
  most once a minute, when another project is opened, the project is saved in another folder
  or its window is closed, and when the editor closes, for every project window, which waits
  for it a few seconds at most), always as the files hold the project, never a change not
  written yet, so the next open takes the project from the cache. A write that is overtaken
  by a newer one stops and leaves the cache before.
