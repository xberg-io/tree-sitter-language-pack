; An RPM spec declares its subpackages and macros; dependencies name other packages.
; The main package name is a preamble tag value rather than a declaration node, so it is not
; tagged here.

(macro_definition
  name: (identifier) @name) @definition.macro

(package
  name: (identifier) @name) @definition.module

(dependency
  name: (word) @name) @reference.module
