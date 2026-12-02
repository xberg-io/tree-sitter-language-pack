; Tables, columns, enums, enum values, refs, projects and table groups are declarations; a
; column type is a use. The same column name under different tables is a separate declaration.

(table_definition
  name: (qualified_name) @name) @definition.class

(column_definition
  name: (identifier) @name) @definition.field

(enum_definition
  name: (qualified_name) @name) @definition.enum

(enum_value
  name: (identifier) @name) @definition.constant

; An unnamed `Ref:` declaration names no relationship; only a named one is a declaration.
(ref_definition
  name: (identifier) @name) @definition.label

(project_definition
  name: (identifier) @name) @definition.module

(table_group_definition
  name: (identifier) @name) @definition.module

(column_definition
  type: (column_type
    name: (identifier) @name) @reference.type)
