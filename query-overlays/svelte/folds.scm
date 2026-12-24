; The grammar's queries extend tree-sitter-html's with `; inherits:`, which the pack does not
; resolve, so both are written out here. The base patterns cover HTML elements.

[
  (element)
  (script_element)
  (style_element)
] @fold

[
  (if_statement)
  (else_if_block)
  (else_block)
  (each_statement)
  (await_statement)
  (then_block)
  (catch_block)
  (key_statement)
  (snippet_statement)
] @fold
