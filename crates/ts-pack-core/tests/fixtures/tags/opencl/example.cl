#include <CL/cl.h>

#define TILE_SIZE 16
#define SQUARE(x) ((x) * (x))

typedef struct Point {
    float x;
    float y;
} Point;

typedef union Value {
    int i;
    float f;
} Value;

typedef Point *PointPtr;
typedef float real;

enum Mode {
    MODE_ADD,
    MODE_MUL = 2
};

__constant float SCALE = 1.5f;
int frame_count = 0;
float weights[TILE_SIZE];

__kernel void vector_add(__global const float *a,
                         __global const float *b,
                         __global float *out,
                         const unsigned int n)
{
    int gid = get_global_id(0);
    if (gid < n) {
        out[gid] = a[gid] + b[gid];
    }
}

float helper(float value)
{
    return SQUARE(value) * SCALE;
}

__global float *row(__global float *matrix, int index)
{
    return matrix + index * TILE_SIZE;
}

void clear(Point *point)
{
    point->x = 0.0f;
    point->y = 0.0f;
}
