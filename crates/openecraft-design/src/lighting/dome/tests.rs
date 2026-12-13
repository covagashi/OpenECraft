use super::*;

#[test]
fn the_patches_cover_the_sky_once() {
    assert_eq!(BANDS.iter().sum::<usize>() + 1, PATCHES);
    let (all, under): (f64, f64) = (0..PATCHES).map(|k| (solid_angle(k), share(k))).fold((0.0, 0.0), |sum, p| (sum.0 + p.0, sum.1 + p.1));
    assert!((all - 2.0 * PI).abs() < 1e-12 && (under - 1.0).abs() < 1e-12, "{all} sr, {under}");
    // The middle of each patch lies in it, and so does every direction inside its bounds.
    for k in 0..PATCHES {
        assert_eq!(patch(centre(k)), k);
        let [[low, high], [from, to]] = bounds(k);
        for (h, t) in [(0.01, 0.01), (0.99, 0.01), (0.01, 0.99), (0.99, 0.99)] {
            let (height, turn) = (low + (high - low) * h, from + (to - from) * t);
            assert_eq!(patch([height.cos() * turn.cos(), height.cos() * turn.sin(), height.sin()]), k, "{k} at {h} {t}");
        }
        assert!((centre(k).iter().map(|c| c * c).sum::<f64>() - 1.0).abs() < 1e-12);
    }
    // The bands are 12° high; the lowest has 30 patches of 12°, the cap is 6° wide.
    assert_eq!((patch([1.0, 0.0, 0.0]), patch([0.0, 1.0, 0.0]), patch([0.0, -1.0, 0.0]), patch([0.0, 0.0, 1.0])), (0, 7, 22, 144));
    assert_eq!(patch([0.0, 85f64.to_radians().cos(), 85f64.to_radians().sin()]), 144);
    assert_eq!(patch([13f64.to_radians().cos(), 0.0, 13f64.to_radians().sin()]), 30);
    assert!((solid_angle(144) - 2.0 * PI * (1.0 - 84f64.to_radians().sin())).abs() < 1e-12);
    // Below the horizon a direction counts as on it.
    assert_eq!(patch([1.0, 0.0, -0.5]), 0);
}
