; Tags for opam files
;
; Package names, versions and dependencies are not tagged: the grammar exposes
; strings only with their quotes.

; Generic variable definitions (for navigation)
(variable
  name: (ident) @name) @definition.variable

; Section definitions
(section
  kind: (ident) @name) @definition.section
