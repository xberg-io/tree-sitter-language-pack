#define DOUBLE(%0) ((%0) * 2)

forward OnReady(value);
forward operator-(left, right);
forward @Callback();
native Module.Func();

Decorator Float:OnValue(value);
Decorator operator+(left, right);
Decorator @Decorated();

enum Status {
    Status_Ready
}

new total;

REGISTER_COMMAND(OnStart);

stock operator*(left, right) {
    return left;
}

public @OnDefined() {
}

public OnStart(value) {
    DOUBLE(value);
    Module.Func();
    @.Callback();
    handlers[0]();
    WRAP(value) {
        total = 1;
    }
    CustomEach(new item : Items) {
        Use(item);
    }
    Query(mysql, using inline OnQuery, "");
    if (value < 0)
        goto done;
    return 1;

done:
    return 0;
}
