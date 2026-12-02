; OpenFGA models: the module, type and condition declarations are named, as is each relation a
; type defines. A relation body names types (in a direct relationship) and other relations (a bare
; name, an `X from Y` tuple, or the condition of a `with` clause).

(module
  name: (identifier) @name) @definition.module

(type_declaration
  name: (extended_identifier) @name) @definition.type

(definition
  relation: (extended_identifier) @name) @definition.field

(condition_declaration
  name: (identifier) @name) @definition.function

; `define viewer: [user, group#member]` names declared types.
(direct_relationship_item
  (extended_identifier) @name) @reference.type

; `define viewer: editor` and `define viewer: [user] or editor`.
(relation_def
  (extended_identifier) @name) @reference.variable

; `define viewer: [user] from parent` names a tupleset and a relation on it.
(indirect_relation
  relation: (extended_identifier) @name) @reference.variable

(indirect_relation
  tupleset: (extended_identifier) @name) @reference.variable

; `define can_view: [user with is_active]` invokes a declared condition.
(conditional
  condition: (identifier) @name) @reference.call
