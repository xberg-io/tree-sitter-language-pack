; Move on Aptos. The grammar ships no tags query.

(module_declaration
  name: (identifier) @name) @definition.module

(module_declaration
  name: (module_identity
    module: (identifier) @name)) @definition.module

(struct_declaration
  name: (identifier) @name) @definition.class

(enum_declaration
  name: (identifier) @name) @definition.enum

(constant_declaration
  name: (identifier) @name) @definition.constant

(function_declaration
  name: (identifier) @name) @definition.function

(call_expression
  function: (name_access_chain
    (identifier) @name .)) @reference.call
