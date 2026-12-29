package Vehicles {
    namespace Units {}
    part def Vehicle;
    part def Car :> Vehicle;
    state def EngineStates;
    enum def Color {
        red;
        blue;
    }
    def Thing;
    part def Engine {}
    part def Truck {
        part engine : Engine;
    }
}
