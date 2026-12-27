;; eclipse-biscuit/tree-sitter-biscuit editors/helix/highlights.scm; upstream names a `nname` node the grammar lacks.
;; Literals
(number) @constant.numeric.integer
(boolean) @constant.builtin.boolean
(string) @string
(bytes) @string
(date) @constant.numeric.integer

;; Comments
(block_comment) @comment.block
(line_comment) @comment.line

;; Variables
(variable) @variable
(param) @variable.parameter

(predicate
  (predicate_name) @function
)

(fact
  (predicate_name) @function
)

;; Keywords
[
  "trusting"
  "check if"
  "check all"
  "reject if"
  "allow if"
  "deny if"
] @keyword

[
  "authority"
  "previous"
] @constant.builtin

[
  "<-"
  "->"
] @keyword.operator

;; Punctuation
[ "," ":" ] @punctuation.delimiter

[ "("
  ")"
  "["
  "]"
  "{"
  "}"
] @punctuation.bracket

[
  "/"
  "*"
  "+"
  "-"
  "&"
  "|"
  "^"
  ">" "<" "<=" ">=" "==" "!="
  "&&"
  "||"
] @operator
