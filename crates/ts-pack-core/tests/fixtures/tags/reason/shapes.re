type shape =
  | Circle(float)
  | Square(float);

type point = {
  x: float,
  y: float,
};

let pi = 3.14;

let area = shape =>
  switch (shape) {
  | Circle(r) => pi *. r *. r
  | Square(s) => s *. s
  };

module Utils = {
  let double = x => x * 2;
  let factor = 2;
};

external log: string => unit = "console.log";

exception NotFound;

let () = log(string_of_float(area(Circle(1.0))));

let%lwt response = fetch();

class counter = {
  val mutable count = 0;
  pub bump = count + 1;
};

class type countable = {
  pub bump: int;
};
