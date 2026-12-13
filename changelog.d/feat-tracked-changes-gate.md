- **Faster moves of symbols in large projects:** moving, turning or mirroring symbols
  no longer checks the device identifiers of the whole project, so the step takes
  well under a millisecond on 2,000 pages instead of about 170 ms. Report blocks that
  follow the project are only copied when they get new pages, in the editor and on the
  command line.
