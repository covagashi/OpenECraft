- **Project folders open from their cache without reading any drawing:** the open cache
  now keeps what the open needs of the drawing of every page (the IDs of the drawn items and
  the files they show), so a project folder opened from its cache reads no drawing at all
  until a page is shown; a drawing changed by git or another program since is read alone.
- **No ID given twice after another program changed a drawing:** a drawing that git or
  another program changed after the project was opened no longer lets a new symbol, wire or
  shape take the ID of one of its items when its page is shown later.
