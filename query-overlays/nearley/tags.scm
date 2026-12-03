; nearley grammar file: each rule declares a nonterminal, and a macro rule declares a reusable
; rule fragment. A bare symbol in a rule body names another rule.

(rule
  (rule_name
    (identifier) @name)) @definition.function

(rule
  (macro_name
    . (identifier) @name)) @definition.macro

(symbol
  (identifier) @name) @reference.call
