import package::math::{square, Cube};

struct Light {
  intensity: f32,
  color: vec3<f32>,
}

alias Radiance = vec3<f32>;

const PI: f32 = 3.14159;
override exposure: f32 = 1.0;

var<private> counter: u32 = 0;
var global_scale: f32;

fn area(light: Light) -> f32 {
  let scaled = light.intensity * 2.0;
  return scaled;
}

fn apply(light: Light) -> f32 {
  let total = area(light) + math::square(light.intensity);
  square(counter);
  counter = counter + 1;
  return total;
}
