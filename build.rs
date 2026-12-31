// Bake two BGRA layers of the same lathed cylinder, with the diffuser dark
// and illuminated. GPUI composites them at runtime; no per-frame CPU raster.
use std::{env, fs, path::PathBuf};
type Color = [f32; 3];
fn mix(a: Color, b: Color, f: f32) -> Color {
    let f = f.clamp(0., 1.);
    std::array::from_fn(|i| a[i] * (1. - f) + b[i] * f)
}
fn bell(v: f32) -> f32 {
    (-v * v).exp()
}
fn metal(v: f32) -> Color {
    [v * 0.97, v, v * 1.025 + 2.]
}
fn surface(x: f32, y: f32, light: f32) -> Color {
    let r = (x * x + ((y + 0.28) / 0.455).powi(2)).sqrt();
    let base = (x * x + ((y - 0.41) / 0.455).powi(2)).sqrt();
    let mut color = [20., 27., 39.];
    let halo = bell((base - 0.96) * 3.5);
    color = mix(color, [5., 83., 198.], light * halo * 0.72);
    color = mix(
        color,
        [4., 9., 18.],
        (1.0 - light * 0.65) * 0.95 * bell(base * 0.96),
    );
    let u = x.clamp(-1., 1.);
    let arc = (1. - u * u).sqrt();
    let floor = 0.41 + 0.455 * arc;
    let edge = 0.26 + 0.455 * arc;
    if x.abs() < 0.968 && y < floor - 0.035 && y > 0.25 {
        let t = (floor - y - 0.035) * 8.;
        let sides = bell((u.abs() - 0.78) * 4.);
        let glass = metal(42. + 35. * bell((t - 0.45) * 4.) + 45. * sides);
        let blue = mix(
            [0., 80., 255.],
            [161., 249., 255.],
            0.65 * bell((t - 0.46) * 4.) + 0.4 * sides,
        );
        color = mix(glass, blue, light);
        if t < 0.12 {
            color = mix(color, [9., 18., 34.], 0.54)
        }
    }
    if x.abs() <= 1. && y >= -0.28 && y < edge {
        let angle = u.asin();
        let v = 134.
            + 55. * (angle * 3.55 + 1.1).cos()
            + 25. * (angle * 8. - 0.7).cos()
            + 78. * bell((u + 0.57) * 8.)
            + 50. * bell((u - 0.66) * 9.)
            - 60. * bell((u - 0.36) * 5.)
            + 2.0 * (angle * 420.).sin()
            + 1.6 * (angle * 817.).cos();
        let bevel = (edge - y) / 0.032;
        color = metal(
            v * (0.95 + 0.05 * arc) + 34. * bell((bevel - 0.88) * 3.) - 70. * bell(bevel * 2.),
        );
    }
    if r < 1.0 {
        let theta = ((y + 0.28) / 0.455).atan2(x);
        let grain = 2.5 * (r * 543.).sin() + 2. * (r * 1032.).cos() + 1.2 * (r * 187.).sin();
        let sheen = 22. * (2. * theta + 0.9).cos()
            + 15. * (4. * theta - 1.2).cos()
            + 8. * (6. * theta + 0.5).sin();
        let mut v = 190. - 22. * x + grain + sheen * (r * 15.).min(1.);
        if r > 0.963 {
            let t = (r - 0.963) / 0.037;
            v += 54. * bell((t - 0.32) * 3.) - 48. * t + 30. * theta.cos() * t;
        }
        color = metal(v);
    }
    color
}
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    for (name, power) in [("dim", 0.), ("lit", 1.)] {
        let mut bytes = Vec::with_capacity(800 * 640 * 4);
        for row in 0..640 {
            for col in 0..800 {
                let mut c = [0.; 3];
                for dx in [0.25, 0.75] {
                    for dy in [0.25, 0.75] {
                        let p = surface(
                            (col as f32 + dx - 400.) / 261.,
                            (row as f32 + dy - 299.) / 261.,
                            power,
                        );
                        for i in 0..3 {
                            c[i] += p[i] * 0.25
                        }
                    }
                }
                bytes.extend_from_slice(&[c[2] as u8, c[1] as u8, c[0] as u8, 255]);
            }
        }
        fs::write(out.join(name), bytes).unwrap();
    }
}
