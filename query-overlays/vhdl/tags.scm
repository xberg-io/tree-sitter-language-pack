; Where a name matches a built-in VHDL library, this grammar types it `library_type` or
; `library_function` instead of `identifier`, so name captures take any node.

(context_declaration
  (identifier) @name) @definition.module

(entity_declaration
  entity: (_) @name) @definition.module

; An architecture implements the entity it names.
(architecture_definition
  architecture: (_) @name) @definition.class

(architecture_definition
  entity: (name (identifier) @name)) @reference.implementation

(package_declaration
  package: (_) @name) @definition.module

(package_instantiation_declaration
  package: (_) @name) @definition.module

(configuration_declaration
  configuration: (_) @name) @definition.module

; A component declares the interface of an entity to instantiate.
(component_declaration
  component: (_) @name) @definition.interface

(constant_declaration
  (identifier_list (_) @name)) @definition.constant

(type_declaration
  type: (_) @name) @definition.type

(subtype_declaration
  type: (_) @name) @definition.type

(enumeration_literal
  constant: (_) @name) @definition.constant

; Functions and procedures, tagged once: a package body defines what its package declares, so a
; body there is claimed untagged and the declaration carries the tag. (A helper only a package body
; defines is not tagged either: a query cannot tell it from one the package declares.)
(package_definition_body
  (subprogram_definition
    [
      (function_specification
        function: (_) @ignore)
      (procedure_specification
        procedure: (_) @ignore)
    ]))

(function_specification
  function: (_) @name) @definition.function

(procedure_specification
  procedure: (_) @name) @definition.function

(signal_declaration
  (identifier_list (_) @name)) @definition.variable

; `entity work.counter(rtl)` names the entity; `u : counter` names a component.
(instantiated_unit
  entity: (name (identifier) @name)) @reference.module

(component_instantiation_statement
  component: (name (identifier) @name)) @reference.module

(subtype_indication
  type: (name . [(identifier) (library_type)] @name)) @reference.type

(function_specification
  type: (name . [(identifier) (library_type)] @name)) @reference.type

; VHDL writes a call and an array index the same way. Only a call with named association
; (`f(x => y)`) is tagged, so an indexed signal is never reported as a call.
((name
  . [(identifier) (library_function)] @name
  . (parenthesis_group
      (association_or_range_list
        (association_element
          (name)
          (conditional_expression))))) @reference.call)
