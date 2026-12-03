; Concerto models. A namespace, the class-like declarations, the enum and the scalar and map types
; declare names; each field and enum property declares its own. A field type, an extends clause,
; a map type and an imported type name reference a declared type.

(namespace_declaration
  (namespace_path) @name) @definition.module

[
  (concept_declaration name: (type_identifier) @name)
  (asset_declaration name: (type_identifier) @name)
  (participant_declaration name: (type_identifier) @name)
  (event_declaration name: (type_identifier) @name)
  (transaction_declaration name: (type_identifier) @name)
] @definition.class

(enum_declaration
  name: (type_identifier) @name) @definition.enum

[
  (scalar_declaration name: (type_identifier) @name)
  (map_declaration name: (type_identifier) @name)
] @definition.type

(enum_property
  name: (identifier) @name) @definition.constant

[
  (string_field name: (identifier) @name)
  (boolean_field name: (identifier) @name)
  (datetime_field name: (identifier) @name)
  (integer_field name: (identifier) @name)
  (long_field name: (identifier) @name)
  (double_field name: (identifier) @name)
  (object_field name: (identifier) @name)
  (relationship_field name: (identifier) @name)
] @definition.field

(extends_clause
  (type_identifier) @name) @reference.type

(object_field
  type: (type_identifier) @name) @reference.type

(relationship_field
  type: (type_identifier) @name) @reference.type

[
  (map_key_type type: (type_identifier) @name)
  (map_value_property type: (type_identifier) @name)
  (map_value_relationship type: (type_identifier) @name)
] @reference.type

(import_types
  (import_path) @name) @reference.module

(type_list_item
  (identifier) @name) @reference.type
