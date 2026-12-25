module 0x1::math {
    const LIMIT: u64 = 10;

    struct Point has copy, drop {
        x: u64,
    }

    enum Shape has drop {
        Circle,
    }

    fun square(x: u64): u64 {
        return x * x
    }

    public fun sum_of_squares(a: u64, b: u64): u64 {
        square(a) + square(b)
    }
}

module geometry {}
