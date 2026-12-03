; A Werkfile `task <name> { ... }` declares a named task. Build recipes are named too, but
; their names are string patterns such as "{profile}/%.o", so the quoted literal cannot yield a
; clean identifier and they are not tagged.

(taskBlock
  name: (identifier) @name) @definition.function
