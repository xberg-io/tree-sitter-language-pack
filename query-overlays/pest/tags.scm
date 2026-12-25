; Grammar rules are the declarations; a rule name used in an expression is a reference. Builtins
; such as `SOI`, `ANY` and `ASCII_DIGIT` are not rules, and an all-capitals rule name parses as `const`.

(grammar_rule
  name: [
    (identifier)
    (const)
  ] @name) @definition.function

([
  (identifier)
  (const)
] @name @reference.call
  (#not-match? @name "^ASCII_"))
