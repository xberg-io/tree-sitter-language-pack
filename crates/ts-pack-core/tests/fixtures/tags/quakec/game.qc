enum class State
{
    STATE_IDLE,
    STATE_RUN
};

float counter;
.float health;

void() think;

void() spawn_it =
{
    local entity e;
    counter = 1;
    counter++;
    !counter;
    e.health = counter + counter;
    e.think();
    think();
};
