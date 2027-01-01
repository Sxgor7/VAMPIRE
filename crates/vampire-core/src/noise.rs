//! Deterministic procedural hash, value noise, FBM, and film/glitch primitives.
//!
//! Zero OS/external RNG dependencies so renders are 100% deterministic across CPU threads
//! and inside EffectCraft's no-import WebAssembly sandbox.

/// Murmur-style avalanche 32-bit integer hash.
#[inline]
pub fn hash_u32(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^= x >> 16;
    x
}

/// Deterministic float in `[0.0, 1.0)` from 2D integer coordinates and seed.
#[inline]
pub fn hash2(x: i32, y: i32, seed: u32) -> f32 {
    let h = hash_u32(
        (x as u32)
            .wrapping_mul(374_761_393)
            ^ (y as u32).wrapping_mul(668_265_263)
            ^ seed.wrapping_mul(2_246_822_519),
    );
    (h & 0x00ff_ffff) as f32 / 16_777_216.0
}

/// Deterministic float in `[0.0, 1.0)` from 3D integer coordinates and seed.
#[inline]
pub fn hash3(x: i32, y: i32, z: i32, seed: u32) -> f32 {
    let h = hash_u32(
        (x as u32).wrapping_mul(374_761_393)
            ^ (y as u32).wrapping_mul(668_265_263)
            ^ (z as u32).wrapping_mul(1_274_126_177)
            ^ seed.wrapping_mul(2_246_822_519),
    );
    (h & 0x00ff_ffff) as f32 / 16_777_216.0
}

/// Smooth 2D value noise in `[0.0, 1.0]`.
#[inline]
pub fn value_noise_2d(x: f32, y: f32, seed: u32) -> f32 {
    let ix = x.floor() as i32;
    let iy = y.floor() as i32;
    let fx = x - ix as f32;
    let fy = y - iy as f32;
    let ux = fx * fx * (3.0 - 2.0 * fx);
    let uy = fy * fy * (3.0 - 2.0 * fy);

    let a = hash2(ix, iy, seed);
    let b = hash2(ix + 1, iy, seed);
    let c = hash2(ix, iy + 1, seed);
    let d = hash2(ix + 1, iy + 1, seed);

    let ab = a + (b - a) * ux;
    let cd = c + (d - c) * ux;
    ab + (cd - ab) * uy
}

/// Smooth 3D value noise in `[0.0, 1.0]`.
pub fn value_noise_3d(x: f32, y: f32, z: f32, seed: u32) -> f32 {
    let ix = x.floor() as i32;
    let iy = y.floor() as i32;
    let iz = z.floor() as i32;
    let fx = x - ix as f32;
    let fy = y - iy as f32;
    let fz = z - iz as f32;
    let ux = fx * fx * (3.0 - 2.0 * fx);
    let uy = fy * fy * (3.0 - 2.0 * fy);
    let uz = fz * fz * (3.0 - 2.0 * fz);

    let lerp = |a: f32, b: f32, t: f32| a + (b - a) * t;

    let n000 = hash3(ix, iy, iz, seed);
    let n100 = hash3(ix + 1, iy, iz, seed);
    let n010 = hash3(ix, iy + 1, iz, seed);
    let n110 = hash3(ix + 1, iy + 1, iz, seed);
    let n001 = hash3(ix, iy, iz + 1, seed);
    let n101 = hash3(ix + 1, iy, iz + 1, seed);
    let n011 = hash3(ix, iy + 1, iz + 1, seed);
    let n111 = hash3(ix + 1, iy + 1, iz + 1, seed);

    let nx00 = lerp(n000, n100, ux);
    let nx10 = lerp(n010, n110, ux);
    let nx01 = lerp(n001, n101, ux);
    let nx11 = lerp(n011, n111, ux);

    let nxy0 = lerp(nx00, nx10, uy);
    let nxy1 = lerp(nx01, nx11, uy);
    lerp(nxy0, nxy1, uz)
}

/// Multi-octave 3D fractal Brownian motion in `[-1.0, 1.0]`.
pub fn fbm_3d(mut x: f32, mut y: f32, mut z: f32, octaves: usize, seed: u32) -> f32 {
    let mut sum = 0.0f32;
    let mut amp = 0.5f32;
    let mut norm = 0.0f32;
    let oct = octaves.clamp(1, 6);
    for i in 0..oct {
        let n = value_noise_3d(x, y, z, seed.wrapping_add(i as u32 * 97)) * 2.0 - 1.0;
        sum += n * amp;
        norm += amp;
        x *= 2.03;
        y *= 2.03;
        z *= 1.97;
        amp *= 0.5;
    }
    if norm > 0.0 { sum / norm } else { 0.0 }
}

/// 2D curl-like displacement field derived from finite differences of FBM potential.
#[inline]
pub fn curl_2d(x: f32, y: f32, z: f32, octaves: usize, seed: u32) -> [f32; 2] {
    let eps = 0.03;
    let n1 = fbm_3d(x, y + eps, z, octaves, seed);
    let n2 = f3d_wrap(x, y - eps, z, octaves, seed);
    let n3 = fbm_3d(x + eps, y, z, octaves, seed);
    let n4 = fbm_3d(x - eps, y, z, octaves, seed);
    let dx = (n1 - n2) / (2.0 * eps);
    let dy = -(n3 - n4) / (2.0 * eps);
    [dx, dy]
}

#[inline]
fn f3d_wrap(x: f32, y: f32, z: f32, octaves: usize, seed: u32) -> f32 {
    fbm_3d(x, y, z, octaves, seed)
}
