(def main () (= 1 1))
(def fact (n) (if (= n 0) 1 (* n (fact (- n 1)))))
(mac m (x) `(+ ,x 1))
(ext write '(c . fd_write) ((fd integer) (buf bytes)) "Write." integer)
