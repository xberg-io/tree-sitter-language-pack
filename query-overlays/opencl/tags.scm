; Struct and union definitions are classes; enums and their enumerators are declarations, as are
; typedefs, functions and macros. Function calls and type uses are references.

(struct_specifier
  name: (type_identifier) @name
  body: (_)) @definition.class

(union_specifier
  name: (type_identifier) @name
  body: (_)) @definition.class

(enum_specifier
  name: (type_identifier) @name
  body: (_)) @definition.enum

(enumerator
  name: (identifier) @name) @definition.constant

(type_definition
  declarator: (type_identifier) @name) @definition.type

(type_definition
  declarator: (pointer_declarator
    declarator: (type_identifier) @name)) @definition.type

(function_definition
  declarator: (function_declarator
    declarator: (identifier) @name)) @definition.function

(function_definition
  declarator: (pointer_declarator
    declarator: (function_declarator
      declarator: (identifier) @name))) @definition.function

(preproc_def
  name: (identifier) @name) @definition.macro

(preproc_function_def
  name: (identifier) @name) @definition.macro

; `__constant` globals are constants; other file-scope declarations are variables. Declarations
; inside a function body are locals and are not tagged.
(translation_unit
  (declaration
    (address_space_qualifier) @_space
    declarator: [
      (identifier) @name
      (init_declarator
        declarator: (identifier) @name)
    ]) @definition.constant
  (#eq? @_space "__constant"))

(translation_unit
  (declaration
    declarator: [
      (identifier) @name
      (init_declarator
        declarator: (identifier) @name)
      (array_declarator
        declarator: (identifier) @name)
    ]) @definition.variable)

(call_expression
  function: (identifier) @name) @reference.call

; A bare `struct point p;` or a typedef name in a parameter is a type use; the definition
; patterns above claim the declaration sites first.
(type_identifier) @name @reference.type
