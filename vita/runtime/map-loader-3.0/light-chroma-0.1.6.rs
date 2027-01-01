// Unreal 2 light hue ranges over three 85-step sectors. Saturation is the
// fraction of white mixed into the hue. The retail FGetHSV uses 84 when
// scaling blue in the final sector, so the endpoint stays exactly red.
pub(crate) fn light_chroma(hue: u8, saturation: u8) -> [f32; 3] {
    let h = f32::from(hue);
    let primary = match hue {
        0..=85 => [(85. - h) / 85., h / 85., 0.],
        86..=170 => [0., (170. - h) / 85., (h - 85.) / 85.],
        _ => [(h - 170.) / 85., 0., (255. - h) / 84.],
    };
    let white = f32::from(saturation) / 255.;
    primary.map(|channel| channel + (1. - channel) * white)
}
