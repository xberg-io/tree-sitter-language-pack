; Quint modules declare operators, constants, variables and type aliases.
(module_definition (qualified_identifier) @name) @definition.module
(operator_definition name: (qualified_identifier) @name) @definition.function
(constant_declaration (qualified_identifier) @name) @definition.constant
(variable_definition (qualified_identifier) @name) @definition.variable
(type_alias (qualified_identifier) @name) @definition.type
