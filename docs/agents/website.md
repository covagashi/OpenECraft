# Website

- **Website:** the demos of `website/` run the code of the library crates; never copy
  a view, a check or an export into it. Pages beside the main one are written by its
  build (`crates/openecraft-site`: symbols, examples, documentation, news) or are
  content files of `website/content/` with their texts in `openecraft-site`'s
  `texts.rs`; a tool of the site is a function of `website/src/tools.rs`. Texts of the page are written in English in
  `index.html` / `site.js` and listed in `website/src/texts.rs` (the tests compare
  both); what the page shows of the project comes from `Studio::call`
  (`website/src/studio.rs`, no UI code, unit tested).
