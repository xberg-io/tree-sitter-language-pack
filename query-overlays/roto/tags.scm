; ~keep Based on queries/tags.scm of github.com/NLnetLabs/tree-sitter-roto (BSD-3-Clause), which puts the
; ~keep role capture on the name and has no `@name`, so it yields no usable tag.

(function_item
  name: (identifier) @name) @definition.function

(filtermap_item
  name: (identifier) @name) @definition.function

(test_item
  name: (identifier) @name) @definition.function

(record_item
  name: (identifier) @name) @definition.class

(enum_item
  name: (identifier) @name) @definition.enum
