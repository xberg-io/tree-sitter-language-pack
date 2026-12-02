; WESL: functions, structs and aliases declare types; struct members, module constants (const and
; override) and module variables are declared too. Calls name functions and type specifiers name
; the types they use. Parameters, `let`/`var` locals and loop variables are not definitions.

(function_decl
  (function_header
    name: (identifier) @name)) @definition.function

(struct_decl
  name: (identifier) @name) @definition.class

(struct_member
  name: (identifier) @name) @definition.field

(type_alias_decl
  name: (identifier) @name) @definition.type

(global_value_decl
  name: (identifier) @name) @definition.constant

(global_variable_decl
  (variable_decl
    name: (identifier) @name)) @definition.variable

; `area(light)`, `math::square(x)` (the called name is the trailing identifier) and a statement
; call. All of these are reference.call.
[
  (call_expression
    (identifier) @name)
  (func_call_statement
    (identifier) @name)
] @reference.call

; `Light` and `vec3` in a parameter, return, member or alias type; in `math::Colour` the type name
; is the trailing identifier.
(type_specifier
  (identifier) @name) @reference.type
