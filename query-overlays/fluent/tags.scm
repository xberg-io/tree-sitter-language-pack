; The grammar's own tags query, with attributes reported as fields: `definition.property` is not a
; tag role.

(message
  (identifier) @name) @definition.variable

(term
  (identifier) @name) @definition.constant

(attribute
  (identifier) @name) @definition.field

(message_reference
  name: (identifier) @name) @reference.variable

(term_reference
  name: (identifier) @name) @reference.class
