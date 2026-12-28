struct Vertex {
    float4 position;
};

union Value {
    float f;
    int i;
} value;

typedef float scalar;

enum Mode { Flat };

class Light {
    void shine();
};

float Light::power(float x) { return x; }

kernel void add(device float* out [[buffer(0)]]) {
    out[0] = 1.0;
}
