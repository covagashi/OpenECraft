- **System dictionary:** a translation dictionary shared by all projects of a computer
  (`dictionary.csv` in the data folder, or the file `OPENECRAFT_DICTIONARY` names, e.g.
  one of the company). `import_system_dictionary` adds the translations of a CSV to it,
  `system_dictionary` shows it. `missing_words` names the translation it has for each
  missing line, and `take_system_translations` copies those into the project in one
  undo step.
