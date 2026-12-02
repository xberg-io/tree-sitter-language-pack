; Varlink declarations: the interface, its named types, errors and methods. The vendored query
; used the role definition.error, which is outside the tag vocabulary, so this overlay replaces
; it. An error is a named type shape; enum members are named constants.

(interface_declaration
  name: (interface_name) @name) @definition.interface

(typedef
  name: (typedef_name (name) @name)) @definition.type

(error
  name: (error_name (name) @name)) @definition.type

(method
  name: (method_name (name) @name)) @definition.method

(enum
  member: (enum_member_name) @name) @definition.constant

; `Ping(Point) -> (Point)` and a field typed `Point` name a declared type.
(typeref
  (name) @name) @reference.type
