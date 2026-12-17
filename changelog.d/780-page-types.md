- **Page types:** every page now has a page type, a library item with flags such as
  *analysed*, *report* or *graphic*. A project can add its own types based on a built-in
  one (`define_page_type`, `set_page_type`), for example draft schematics that stay out
  of the netlist. Project folders and their archives saved by this version no longer open
  in older versions, which would read them without the page types.
