; GNU ld linker scripts. Output sections, memory regions, program headers and assignments declare
; names; a symbol used in an expression, a parenthesised symbol (`ORIGIN(RAM)`) and the `ENTRY`
; argument reference one. The location counter `.` is skipped.

(section
  (NAME) @name) @definition.section

(overlay_section
  (NAME) @name) @definition.section

(memory_spec
  (NAME) @name) @definition.variable

(phdr
  (NAME) @name) @definition.label

((assignment
  (NAME) @name) @definition.variable
  (#not-eq? @name "."))

; `PT_LOAD`, `PT_DYNAMIC` and friends are segment-type keywords, not symbols.
(phdr_type
  (exp
    (SYMBOLNAME) @ignore))

((exp
  (SYMBOLNAME) @name) @reference.variable
  (#not-eq? @name "."))

(paren_script_name
  (NAME) @name) @reference.variable

(statement_anywhere
  "ENTRY"
  "("
  (NAME) @name) @reference.variable
