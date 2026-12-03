; Cylc workflow configuration. A task is declared by its `[[task]]` section under `[runtime]`.
;
; Graph tasks are not tagged: `nametag` accepts spaces, so a task followed by an arrow (`prep =>`
; in a graph string) carries the separating space in its name, and a task that repeats in one
; graph would be a second definition under the same parent. The graph references the task that
; its runtime section declares.

(runtime_section
  (task_section
    name: (namespace
      (task_name
        (nametag) @name)))) @definition.function
