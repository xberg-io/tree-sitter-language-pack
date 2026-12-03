# Arithmetic grammar: rules are definitions and symbols name other rules.
@builtin "number.ne"
@include "common.ne"

@{%
const { makeNode } = require("./ast.js");
%}

main -> expression

expression -> expression "+" term | expression "-" term | term

term -> number | "(" expression ")" | pair

number -> [0-9]:+ {% d => parseInt(d[0].join(""), 10) %}

pair[X] -> $X "," $X
