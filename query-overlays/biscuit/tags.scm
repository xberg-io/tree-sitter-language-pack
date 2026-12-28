; SPDX-FileCopyrightText: 2023 Clément Delafargue <clement@delafargue.name>
;
; SPDX-License-Identifier: Apache-2.0

; Rules - tag the head predicate name
(rule
  head: (predicate
    (predicate_name) @name)) @definition.function

; Facts - tag the fact name
(fact
  (predicate_name) @name) @definition.function
