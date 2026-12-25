; Based on queries/locals.scm of https://github.com/airblast-dev/tree-sitter-gdshader.
; `declaration` and `expression` are supertypes, which have no fields of their own: an ABI 15
; parser records that and rejects such a pattern as impossible, so the fields are matched on the
; concrete nodes. Operands are already captured by `(expression/identifier)`.

(function_definition
  declarator: (identifier) @local.definition)

(const_declaration
  declarator: (identifier) @local.definition)

(uniform_declaration
  declarator: (identifier) @local.definition)

(variable_declaration
  declarator: (identifier) @local.definition)

(varying_declaration
  declarator: (identifier) @local.definition)

(init_declarator
  declarator: (identifier) @local.definition)

(array_declarator
  declarator: (identifier) @local.definition)

(parameter_declaration
  declarator: (identifier) @local.definition)

(assignment_expression
  left: (identifier) @local.reference)

(expression/identifier) @local.reference

(compound_statement) @local.scope
