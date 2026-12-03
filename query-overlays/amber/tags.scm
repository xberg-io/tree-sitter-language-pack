; Amber. A `fun` declares a function and a top-level `let`/`const` declares a global variable or
; constant; an assignment inside a function body mutates an existing variable, so only the top
; level declares. A call names a function, an import path names a module, and a type annotation
; names a type.

(function_definition
  name: (variable) @name) @definition.function

(source_file
  (variable_init
    "const"
    (variable_assignment
      (variable) @name))) @definition.constant

(source_file
  (variable_init
    "let"
    (variable_assignment
      (variable) @name))) @definition.variable

(function_call
  name: (variable) @name) @reference.call

(import_statement
  (string
    (string_content) @name)) @reference.module

(type_name
  (type_name_symbol) @name) @reference.type
