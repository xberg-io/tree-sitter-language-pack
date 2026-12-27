; ~keep Self-contained: the pack does not resolve `; inherits:`. Concatenated from:
; ~keep   github.com/grammar-grove/tree-sitter-c (MIT)
; ~keep   github.com/grammar-grove/tree-sitter-cpp (MIT)
; ~keep   github.com/VladimirMakaev/tree-sitter-objcpp (MIT)
; ~keep Removed, absent from this grammar: newer C extensions and C++20 modules.

; ~keep ---- C (vendored as the C++ grammar's base highlights) ----

; Copied from grammar-grove/tree-sitter-c queries/highlights.scm at 5158eb0df7685415aba1eee4e36c1400d5b6b3c3.
; Patterns naming nodes the C++ grammar lacks are removed. The C++ queries in ../highlights.scm add to these.

(identifier) @variable

((identifier) @constant
 (#match? @constant "^[A-Z][A-Z\\d_]*$"))

"_Generic" @keyword
"break" @keyword
"case" @keyword
"const" @keyword
"continue" @keyword
"default" @keyword
"do" @keyword
"else" @keyword
"enum" @keyword
"extern" @keyword
"for" @keyword
"if" @keyword
"inline" @keyword
"return" @keyword
"sizeof" @keyword
"static" @keyword
"struct" @keyword
"switch" @keyword
"typedef" @keyword
"union" @keyword
"volatile" @keyword
"while" @keyword
"goto" @keyword
"va_arg" @function

"#define" @keyword
"#elif" @keyword
"#else" @keyword
"#endif" @keyword
"#if" @keyword
"#ifdef" @keyword
"#ifndef" @keyword
"#include" @keyword
(preproc_directive) @keyword

"=" @operator
"+=" @operator
"-=" @operator
"*=" @operator
"/=" @operator
"%=" @operator
"&=" @operator
"|=" @operator
"^=" @operator
"<<=" @operator
">>=" @operator

"++" @operator
"--" @operator

"+" @operator
"-" @operator
"*" @operator
"/" @operator
"%" @operator
"~" @operator
"&" @operator
"|" @operator
"^" @operator
"<<" @operator
">>" @operator

"!" @operator
"&&" @operator
"||" @operator

"==" @operator
"!=" @operator
"<" @operator
">" @operator
"<=" @operator
">=" @operator

"->" @operator

"?" @operator
":" @operator

"." @delimiter
";" @delimiter

(string_literal) @string
(system_lib_string) @string

(null) @constant
(number_literal) @number
(char_literal) @number

(field_identifier) @property
(statement_identifier) @label
(type_identifier) @type
(primitive_type) @type
(sized_type_specifier) @type

(call_expression
  function: (identifier) @function)
(call_expression
  function: (field_expression
    field: (field_identifier) @function))
(function_declarator
  declarator: (identifier) @function)
(preproc_function_def
  name: (identifier) @function.special)

(comment) @comment

; ~keep ---- C++ ----

; Functions

(call_expression
  function: (qualified_identifier
    name: (identifier) @function))

(template_function
  name: (identifier) @function)

(template_method
  name: (field_identifier) @function)

(template_function
  name: (identifier) @function)

(function_declarator
  declarator: (qualified_identifier
    name: (identifier) @function))

(function_declarator
  declarator: (field_identifier) @function)

; Types

((namespace_identifier) @type
 (#match? @type "^[A-Z]"))

(auto) @type

; Constants

(this) @variable.builtin
(null "nullptr" @constant)

; Keywords

[
 "catch"
 "class"
 "co_await"
 "co_return"
 "co_yield"
 "constexpr"
 "constinit"
 "consteval"
 "delete"
 "explicit"
 "final"
 "friend"
 "mutable"
 "namespace"
 "noexcept"
 "new"
 "override"
 "private"
 "protected"
 "public"
 "template"
 "throw"
 "try"
 "typename"
 "using"
 "concept"
 "requires"
 "virtual"
] @keyword

; Strings

(raw_string_literal) @string

; ~keep ---- Objective-C++ ----

; ObjC @ keywords
[
  "@interface"
  "@implementation"
  "@protocol"
  "@end"
  "@class"
  "@import"
  "@compatibility_alias"
  "@autoreleasepool"
  "@synchronized"
  "@try"
  "@catch"
  "@finally"
  "@throw"
  "@selector"
  "@encode"
  "@available"
  "@synthesize"
  "@dynamic"
  "@property"
  "@optional"
  "@required"
] @keyword

; NS_ENUM/NS_OPTIONS macro keywords
[
  "NS_ENUM"
  "NS_OPTIONS"
  "NS_CLOSED_ENUM"
  "NS_ERROR_ENUM"
  "CF_ENUM"
  "CF_OPTIONS"
  "CF_CLOSED_ENUM"
] @keyword

; Visibility specifiers
(visibility_specification) @keyword.modifier

; ObjC type qualifiers
[
  "__covariant"
  "__contravariant"
] @keyword.modifier

; ARC / nullability qualifiers and storage class specifiers
; (ObjC-specific keywords handled by external scanner, matched via parent nodes)
(type_qualifier) @keyword.modifier

; ObjC built-in types
[
  "BOOL"
  "IMP"
  "SEL"
  "Class"
  "id"
] @type.builtin

; Method declarations
(method_declaration
  ["+" "-"] @keyword.function)

(method_definition
  ["+" "-"] @keyword.function)

; Method names in declarations
(method_declaration
  (identifier) @function.method)

(method_definition
  (identifier) @function.method)

; Message expression method names
(message_expression
  method: (identifier) @function.method)

; Message expression receiver
(message_expression
  receiver: (identifier) @variable)

; Selector expression
(selector_expression
  (method_identifier
    (identifier) @function.method))

; Protocol names
(protocol_declaration
  (identifier) @type)

(protocol_forward_declaration
  (identifier) @type)

(protocol_reference_list
  (identifier) @type)

; Class names in declarations
(class_interface
  (identifier) @type)

(class_implementation
  (identifier) @type)

(class_forward_declaration
  (identifier) @type)

; Category names
(class_interface
  category: (identifier) @label)

(class_implementation
  category: (identifier) @label)

; Superclass
(class_interface
  superclass: (identifier) @type)

(class_implementation
  superclass: (identifier) @type)

; Property attributes
(property_attribute
  (identifier) @property)

; Property name (in struct_declaration context)
(property_declaration
  (struct_declaration
    (struct_declarator
      (identifier) @property)))

; Property name (pointer declarator)
(property_declaration
  (struct_declaration
    (struct_declarator
      (pointer_declarator
        declarator: (identifier) @property))))

; @synthesize/@dynamic property names
(property_implementation
  (identifier) @property)

; Module path
(module_import
  path: (identifier) @module)

; Availability specifiers
(availability_attribute_specifier) @attribute

; @ prefix as punctuation
"@" @punctuation.special

; Block literal ^ as operator
(block_literal
  "^" @operator)

; Block pointer declarator ^ as operator
(block_pointer_declarator
  "^" @operator)

; Dictionary/array literal brackets
(dictionary_literal
  ["{" "}"] @punctuation.bracket)

(array_literal
  ["[" "]"] @punctuation.bracket)

; ObjC string literal @ prefix
(string_literal
  "@" @string.special)

; Version numbers
(version_number) @number

; Platform names
(platform) @constant.builtin
