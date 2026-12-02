; FreeBASIC routines and module variables. The vendored query only tagged Sub and Function
; declarations, and used the function role for both; this overlay adds top-level Dim variables,
; calls and type uses. A Dim inside a routine is a local, not a definition, so only Dim statements
; directly under the source file are tagged.

(sub_declaration
  name: (identifier) @name) @definition.function

(function_declaration
  name: (identifier) @name) @definition.function

(source_file
  (dim_statement
    name: (identifier) @name)) @definition.variable

; `Greet("world")` and `Str(value)`.
(call_expression
  function: (identifier) @name) @reference.call

; `Dim total As Integer`, `Function Add(...) As Integer` and parameter types.
(type_identifier) @name @reference.type
