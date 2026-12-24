; The fork also tags `extends`, `include` and `import` targets, but `lit_string` keeps its quotes and
; has no child for the bare path, so those patterns are left out.

(macro_statement
  name: (identifier) @name) @definition.macro

(block_statement
  name: (identifier) @name) @definition.function

(set_statement
  name: (identifier) @name) @definition.constant

(set_block_statement
  name: (identifier) @name) @definition.constant

(import_statement
  alias: (identifier) @name) @definition.module

(fn_call
  fn_name: (identifier) @name) @reference.call

(fn_call
  fn_name: (attribute
    attribute: (identifier) @name)) @reference.call
