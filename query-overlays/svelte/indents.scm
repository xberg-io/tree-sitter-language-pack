; The grammar's queries extend tree-sitter-html's with `; inherits:`, which the pack does not
; resolve, so both are written out here. The base patterns cover HTML elements.

[
  (element)
  (script_element)
  (style_element)
] @indent.begin

[
  (if_statement)
  (each_statement)
  (await_statement)
  (key_statement)
  (snippet_statement)
] @indent.begin

(if_end
  "}" @indent.end)

(each_end
  "}" @indent.end)

(await_end
  "}" @indent.end)

(key_end
  "}" @indent.end)

(snippet_end
  "}" @indent.end)

[
  (if_end)
  (else_if_block)
  (else_block)
  (each_end)
  (await_end)
  (key_end)
  (snippet_end)
] @indent.branch
