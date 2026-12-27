; Upstream query with the Use dependency mapped to @reference.module.

(use_statement
  (file_path) @name) @reference.module

(class_definition
  (class_header
    name: (identifier) @name) @definition.class)

(class_definition
  (procedure_definition
    (procedure_header
      name: (identifier) @name) @definition.method))
