; ProVerif declares types, functions, events, tables and process macros at the top
; level, and constants and free names without a named field.
(type_def name: (ident) @name) @definition.class
(function_def name: (ident) @name) @definition.function
(function_macro_def name: (ident) @name) @definition.function
(decl_event name: (ident) @name) @definition.function
(decl_pred name: (ident) @name) @definition.function
(decl_table name: (ident) @name) @definition.class
(decl_process_macro name: (ident) @name) @definition.function
(decl_const (ident) @name) @definition.constant
(decl_free (ident) @name) @definition.variable
