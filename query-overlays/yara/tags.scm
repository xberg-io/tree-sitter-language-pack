; Rules are the named declarations; a rule use in a condition is a reference. String identifiers
; are named constants, defined in `strings:` and used in `condition:`. Metadata keys are neither.

(rule_definition
  name: (identifier) @name) @definition.class

(string_definition
  name: (string_identifier
    (identifier) @name)) @definition.constant

; `$magic` in a condition; definitions above claim the same node in `strings:`.
(string_identifier
  (identifier) @name) @reference.constant

; Metadata keys and tags are not references.
(meta_definition
  key: (identifier) @ignore)

(tag_list
  (identifier) @ignore)

; A bare identifier in a condition names a rule.
(identifier) @name @reference.class
