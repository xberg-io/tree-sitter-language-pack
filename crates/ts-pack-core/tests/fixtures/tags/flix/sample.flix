mod Geometry {

    pub trait Shape[a] {
        type Elm: Type
        pub def area(x: a): Int32
    }

    instance Shape[Int32] {
        type Elm = Int32
        pub def area(x: Int32): Int32 = x
    }

    pub enum Color with Eq {
        case Red
        case Green
    }

    pub struct Point[r] {
        x: Int32,
        y: Int32
    }

    pub eff Logger {
        def log(msg: String): Unit
    }

    pub type alias Size = Int32

    pub def describe(c: a): String with ToString[a] = ToString.toString(c)

    pub def total(n: Int32): Int32 =
        def go(k: Int32): Int32 = k;
        go(n)

    pub def interop(): String \ IO = {
        let sb = new StringBuilder();
        sb.append("x");
        new AutoCloseable {
            def close(): Unit = ()
        };
        sb.toString()
    }
}
