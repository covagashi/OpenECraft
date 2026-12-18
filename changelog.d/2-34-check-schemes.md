- **Check schemes:** check schemes are library items of the project. A scheme says per check
  whether it runs, the level of its messages and its category, and per kind of message its
  level; the project names the scheme it uses (`list_check_schemes`, `define_check_scheme`,
  `use_check_scheme`, `delete_check_scheme`; `set_check` takes a severity and a category).
  The checks switched off and the message levels of an existing project become its scheme
  `project` when it opens, and a check scheme file imports into a scheme. Project folders and
  their archives saved by this version no longer open in older versions, which would read them
  without the check schemes.
