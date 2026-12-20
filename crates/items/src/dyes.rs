const CHANNEL: i32 = 0xFF;

pub fn mix_dyes(current: Option<i32>, colors: &[i32]) -> i32 {
    let channels = |color: i32| {
        [
            (color >> 16) & CHANNEL,
            (color >> 8) & CHANNEL,
            color & CHANNEL,
        ]
    };
    let mut totals = [0; 3];
    let mut intensity = 0;
    let mut count = 0;
    for color in current.iter().chain(colors) {
        let parts = channels(*color);
        intensity += parts.iter().max().copied().unwrap_or(0);
        for (total, part) in totals.iter_mut().zip(parts) {
            *total += part;
        }
        count += 1;
    }
    let averages = totals.map(|total| total / count);
    let average_intensity = intensity as f32 / count as f32;
    let result_intensity = averages.iter().max().copied().unwrap_or(0) as f32;
    let [red, green, blue] = averages
        .map(|channel| ((channel as f32 * average_intensity / result_intensity) as i32) & CHANNEL);
    (red << 16) | (green << 8) | blue
}
