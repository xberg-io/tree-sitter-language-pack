; Upstream query with its roles mapped onto the allowed set.  Names whose role
; depends on the field (a library's own name vs. a module list) are not tagged.

; Library dependencies, including (re_export ...)
(stanza_field
  (library_name) @name) @reference.module

; Package dependencies in dune-project
(package_dep
  (package_name) @name) @reference.module

; Public names; "-" means no public name
(stanza_field
  (public_name) @name
  (#not-eq? @name "-")) @definition.module

; Rule targets
(stanza_field
  (file_name_target
    (file_name) @name)) @definition.function
