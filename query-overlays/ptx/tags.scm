; PTX declares kernels, device functions, globals, constants and per-function
; registers; labels are branch targets.
(func_declaration (identifier) @name) @definition.function
(entry_declaration (identifier) @name) @definition.function
(label (identifier) @name) @definition.label
(global_declaration (identifier) @name) @definition.variable
(const_declaration (identifier) @name) @definition.constant
(variable_declaration (identifier) @name) @definition.variable
