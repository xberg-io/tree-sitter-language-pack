class Counter extends Actor;

var int Total;

function int Add(int Amount)
{
    Total = Total + Amount;
    return Total;
}

function Setup()
{
    local Widget W;
    local Texture Icon;

    Add(1);
    W = new Package'Widget';
    Icon = Texture'HudIcon';
}
