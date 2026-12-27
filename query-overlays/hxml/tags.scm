; Classes referenced by --main, --run, -x and dot paths
(type_path) @name @reference.class

(define
  (define_key) @name) @definition.constant

(undefine
  (define_key) @name) @reference.constant

(library
  (name) @name) @reference.module

(include
  (file) @name) @reference.module

(resource
  name: (resource_name) @name) @definition.constant
