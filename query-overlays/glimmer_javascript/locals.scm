; ~keep Self-contained: the pack does not resolve `; inherits:`. Concatenated from:
; ~keep   github.com/grammar-grove/tree-sitter-javascript (MIT)

; ~keep ---- JavaScript ----

; Scopes
;-------

[
  (statement_block)
  (function_expression)
  (arrow_function)
  (function_declaration)
  (method_definition)
] @local.scope

; Definitions
;------------

(pattern/identifier) @local.definition

(variable_declarator
  name: (identifier) @local.definition)

; References
;------------

(identifier) @local.reference
