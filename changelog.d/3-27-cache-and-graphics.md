- **Project folders open from their cache without reading any drawing:** the open cache
  now keeps what the open needs of the drawing of every page (the IDs of the drawn items and
  the files they show), so a project folder opened from its cache reads no drawing at all
  until a page is shown; a drawing changed by git or another program since is read alone.
