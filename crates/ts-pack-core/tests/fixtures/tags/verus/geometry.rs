use vstd::prelude::*;

macro_rules! square {
    ($x:expr) => {
        $x * $x
    };
}

verus! {

mod geometry {
    pub struct Point {
        pub x: u64,
    }

    pub enum Shape {
        Dot,
        Empty,
    }

    union Bits {
        whole: u32,
        fraction: f32,
    }

    type Coordinate = u64;

    trait Area {
        fn area(&self) -> u64;
    }

    impl Area for Point {
        fn area(&self) -> u64 {
            square!(self.x)
        }
    }

    impl Point {
        fn doubled(&self) -> u64 {
            self.area()
        }
    }
}

fn larger(a: u64, b: u64) -> (result: u64)
    ensures
        result >= a,
{
    if a >= b {
        a
    } else {
        b
    }
}

fn main() {
    let x = larger(1, 2);
}

} // verus!
