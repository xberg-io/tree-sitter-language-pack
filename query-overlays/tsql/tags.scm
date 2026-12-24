; `id_` keeps the brackets or quotes of a delimited identifier and has no child for the bare name,
; so declarations named that way are not tagged.

(create_table
  name: (object_name
    name: (id_) @name
      (#not-match? @name "^[\\[\"]"))) @definition.class

(create_view
  name: (object_name
    name: (id_) @name
      (#not-match? @name "^[\\[\"]"))) @definition.class

(create_procedure
  name: (object_name
    name: (id_) @name
      (#not-match? @name "^[\\[\"]"))) @definition.function

(create_function
  name: (object_name
    name: (id_) @name
      (#not-match? @name "^[\\[\"]"))) @definition.function

(create_table
  (table_element_list
    (column_definition
      name: (id_) @name
      (#not-match? @name "^[\\[\"]")) @definition.field))

(references_clause
  table: (object_name
    name: (id_) @name
      (#not-match? @name "^[\\[\"]"))) @reference.class
