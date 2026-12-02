; Grammar rules are the declarations; a rule name used in an expression is a reference. Builtins
; such as `SOI` and `ANY` are not rules.

(grammar_rule
  name: (identifier) @name) @definition.function

; A node tag names a parse-tree node, not a grammar rule.
(node_tag
  (identifier) @ignore)

(identifier) @name @reference.call
