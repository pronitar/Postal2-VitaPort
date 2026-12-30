pub fn key(path: &str) -> u64 {
    path.bytes().fold(0xcbf29ce484222325u64, |h, b| {
        (h ^ b.to_ascii_lowercase() as u64).wrapping_mul(0x100000001b3)
    })
}

// Continuous IMA stream, reset to predictor/index 0 at each entry. Low nibble comes first.
const STEPS: [i32; 89] = [
    7, 8, 9, 10, 11, 12, 13, 14, 16, 17, 19, 21, 23, 25, 28, 31, 34, 37, 41, 45, 50, 55, 60, 66,
    73, 80, 88, 97, 107, 118, 130, 143, 157, 173, 190, 209, 230, 253, 279, 307, 337, 371, 408, 449,
    494, 544, 598, 658, 724, 796, 876, 963, 1060, 1166, 1282, 1411, 1552, 1707, 1878, 2066, 2272,
    2499, 2749, 3024, 3327, 3660, 4026, 4428, 4871, 5358, 5894, 6484, 7132, 7845, 8630, 9493,
    10442, 11487, 12635, 13899, 15289, 16818, 18500, 20350, 22385, 24623, 27086, 29794, 32767,
];
#[derive(Default)]
pub struct Ima {
    sample: i32,
    index: i32,
}
impl Ima {
    pub fn decode(&mut self, code: u8) -> i32 {
        let step = STEPS[self.index as usize];
        let mut delta = step >> 3;
        if code & 4 != 0 {
            delta += step;
        }
        if code & 2 != 0 {
            delta += step >> 1;
        }
        if code & 1 != 0 {
            delta += step >> 2;
        }
        self.sample =
            (self.sample + if code & 8 != 0 { -delta } else { delta }).clamp(-32768, 32767);
        self.index = (self.index + [-1, -1, -1, -1, 2, 4, 6, 8][(code & 7) as usize]).clamp(0, 88);
        self.sample
    }
    #[allow(dead_code)]
    pub fn encode(&mut self, s: i32) -> u8 {
        let diff = s - self.sample;
        let code = ((diff.abs() * 4 / STEPS[self.index as usize]).min(7) as u8)
            | if diff < 0 { 8 } else { 0 };
        self.decode(code);
        code
    }
}
