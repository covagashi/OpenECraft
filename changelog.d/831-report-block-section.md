- **Section of a report block:** a report block can name the section of its pages
  (*Section* in the report blocks window, `section` of `set_report_block`); without one
  its pages stay in the section of its first page. The pages of a block stay together:
  a first page moved into another section takes the others with it at the next
  *Generate*, and when fewer pages are needed the first page stays instead of the
  block falling back into the section it came from (#831).
