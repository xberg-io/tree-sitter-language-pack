; ~keep Self-contained: the pack does not resolve `; inherits:`. Concatenated from:
; ~keep   github.com/grammar-grove/tree-sitter-cpp (MIT)
; ~keep   github.com/VladimirMakaev/tree-sitter-objcpp (MIT)

; ~keep ---- C++ ----

(struct_specifier name: (type_identifier) @name body:(_)) @definition.class

(declaration type: (union_specifier name: (type_identifier) @name)) @definition.class

(function_declarator declarator: (identifier) @name) @definition.function

(function_declarator declarator: (field_identifier) @name) @definition.function

(function_declarator declarator: (qualified_identifier scope: (namespace_identifier) @local.scope name: (identifier) @name)) @definition.method

(type_definition declarator: (type_identifier) @name) @definition.type

(enum_specifier name: (type_identifier) @name) @definition.type

(class_specifier name: (type_identifier) @name) @definition.class

; ~keep ---- Objective-C++ ----

; Class definitions
; ~keep Anchored to the keyword: upstream's unanchored form also tags superclass and category names.
(class_interface
  "@interface"
  .
  (identifier) @name) @definition.class

(class_implementation
  "@implementation"
  .
  (identifier) @name) @definition.class

; Protocol definitions
(protocol_declaration
  (identifier) @name) @definition.interface

; Method declarations
(method_declaration
  (identifier) @name) @definition.method

; Method definitions
(method_definition
  (identifier) @name) @definition.method

; Property declarations
(property_declaration
  (struct_declaration
    (struct_declarator
      (identifier) @name))) @definition.field

(property_declaration
  (struct_declaration
    (struct_declarator
      (pointer_declarator
        declarator: (identifier) @name)))) @definition.field

; Message sends (references)
(message_expression
  receiver: (identifier) @name) @reference.call

(message_expression
  method: (identifier) @name) @reference.call

; Module imports
(module_import
  path: (identifier) @name) @reference.module
