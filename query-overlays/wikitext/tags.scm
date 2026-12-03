; A wikitext heading names its section; a wikilink target names a page, so a `Page#Anchor` target
; names the anchor too. The grammar folds the spaces of `== Title ==` into the heading text node,
; so `#strip!` trims them for consumers that evaluate predicates; a heading with no text node
; (only a template or a link) declares no name.

((heading1 title: (text) @name) @definition.section
  (#strip! @name "^\\s+|\\s+$"))

((heading2 title: (text) @name) @definition.section
  (#strip! @name "^\\s+|\\s+$"))

((heading3 title: (text) @name) @definition.section
  (#strip! @name "^\\s+|\\s+$"))

((heading4 title: (text) @name) @definition.section
  (#strip! @name "^\\s+|\\s+$"))

((heading5 title: (text) @name) @definition.section
  (#strip! @name "^\\s+|\\s+$"))

((heading6 title: (text) @name) @definition.section
  (#strip! @name "^\\s+|\\s+$"))

((wikilink
  target: (wikilink_page
    (page_name_segment) @name)) @reference.label
  (#strip! @name "^\\s+|\\s+$"))
