; Component definitions (addrmap, reg, mem, ...) are classes and enum definitions are enums;
; component instances and explicit type uses are references. Properties and parameters are not
; declarations.

(component_named_def
  id: (id) @name) @definition.class

(enum_def
  (id) @name) @definition.enum

(enum_entry
  (id) @name) @definition.constant

(component_inst
  id: (id) @name) @definition.field

(explicit_component_inst
  id: (id) @name) @reference.type
