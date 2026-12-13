- **Report pages that follow the project in the history log:** the pages that report blocks add or remove after a
  change in the editor are now logged as `follow_report_blocks` within the undo step of that change. A change in the
  editor that cannot be made an undo step (it touches an object holding a value that is no number) is taken back and
  told, as on the command line, instead of being kept without a step
  ([#886](https://github.com/nilres/OpenECraft/issues/886)).
