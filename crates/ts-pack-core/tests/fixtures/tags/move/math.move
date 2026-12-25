module geometry::math {
    use std::vector;

    const LIMIT: u64 = 10;

    public struct Point has copy, drop {
        x: u64,
    }

    public native struct Handle;

    public enum Shape has drop {
        Circle,
    }

    public native fun length(x: u64): u64;

    public macro fun twice($x: u64): u64 {
        $x + $x
    }

    public fun max(a: u64, b: u64): u64 {
        if (a > b) { return a };
        b
    }

    fun square(x: u64): u64 {
        x * x
    }

    public fun sum_of_squares(a: u64, b: u64): u64 {
        square(a) + square(b)
    }
}
