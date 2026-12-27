module Shapes {
  trait Shape {
    function Sides(): int
  }

  datatype Color = Red | Green

  newtype Small = int

  type Id = int

  const Origin: int := 0

  class Square extends Shape {
    var side: int

    constructor Init(s: int) {
      side := s;
    }

    function Area(): int { side }

    method Paint(c: Color) {
    }
  }

  iterator Count(n: int) yields (x: int) {
  }
}
