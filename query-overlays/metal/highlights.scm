; ~keep Self-contained: the pack does not resolve `; inherits:`. Concatenated from:
; ~keep   github.com/grammar-grove/tree-sitter-c (MIT) at 5158eb0df7685415aba1eee4e36c1400d5b6b3c3
; ~keep   github.com/grammar-grove/tree-sitter-cpp (MIT) at 62eb57c94aecfd08b5709a7197b9dc2eb91a6ac3
; ~keep   github.com/Jack-Adam-Mwanzo/tree-sitter-metal (MIT)
; ~keep Patterns naming nodes this grammar lacks are removed.

; ~keep ---- C ----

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

((namespace_identifier) @type
 (#match? @type "^[A-Z]"))

(auto) @type

(this) @variable.builtin

(null "nullptr" @constant)

(module_name
  (identifier) @module)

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
 "import"
 "export"
 "module"
] @keyword

(raw_string_literal) @string

; ~keep ---- Metal ----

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

((namespace_identifier) @type
 (#match? @type "^[A-Z]"))

(auto) @type

(this) @variable.builtin

(null "nullptr" @constant)

(module_name
  (identifier) @module)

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
 "import"
 "export"
 "module"
] @keyword

(raw_string_literal) @string
