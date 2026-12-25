; The grammar's own query, with modules limited to definitions: it also tags `use std::vector;`.

(module_definition
  module_identity: (module_identity
    module: (module_identifier) @name)) @definition.module

(function_definition
  name: (function_identifier) @name) @definition.function

(native_function_definition
  name: (function_identifier) @name) @definition.function

(macro_function_definition
  name: (function_identifier) @name) @definition.macro

(struct_definition
  name: (struct_identifier) @name) @definition.class

(native_struct_definition
  name: (struct_identifier) @name) @definition.class

(enum_definition
  name: (enum_identifier) @name) @definition.class

(constant
  name: (constant_identifier) @name) @definition.constant

(call_expression
  (name_expression
    access: (module_access
      member: (identifier) @name))) @reference.call
