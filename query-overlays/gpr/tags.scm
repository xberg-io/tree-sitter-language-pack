; Projects and packages are modules, variables and typed strings are declarations. Variable,
; attribute and type uses are references.

(project_declaration
  name: (name) @name) @definition.module

(package_declaration
  name: (identifier) @name) @definition.module

(variable_declaration
  name: (identifier) @name) @definition.variable

(typed_string_declaration
  name: (identifier) @name) @definition.type

(variable_declaration
  type: (name
    (identifier) @name)) @reference.type

(variable_reference
  (name) @name) @reference.variable

; `for Default_Switches ("Ada") use (...)` names an attribute value, not a new entity.
(attribute_declaration
  name: (identifier) @name) @reference.variable
