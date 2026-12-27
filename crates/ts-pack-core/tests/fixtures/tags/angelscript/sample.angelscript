namespace Game {
    typedef float real;
    funcdef void Callback(int value);

    enum Color { Red, Green }

    interface IShape {
        int area();
    }

    mixin class Movable {
        void move() {}
    }

    class Square : IShape {
        int side { get; set; }

        int area() { return side; }
    }

    int twice(int x) { return x * 2; }

    void run() {
        Square square;
        twice(1);
        Game::twice(2);
        square.area();
    }
}
