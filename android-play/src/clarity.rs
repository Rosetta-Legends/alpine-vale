//! Recover local contrast in the small, supersampled actor frames before upload.

fn luma(row: &[[u8; 4]], out: &mut [i32]) {
    for (&[r, g, b, a], y) in row.iter().zip(out) {
        // Exclude the antialiased silhouette and the atlas padding from the filter.
        *y = if a == 255 {
            (54 * r as i32 + 183 * g as i32 + 19 * b as i32 + 128) >> 8
        } else {
            -1
        };
    }
}

pub(crate) fn sharpen(bytes: &mut [u8], width: usize) {
    let (pixels, _) = bytes.as_chunks_mut::<4>();
    if width < 3 || pixels.len() < 3 * width {
        return;
    }
    // Retain three unmodified rows so the in-place pass has no directional bias.
    let mut rows = pixels.chunks_exact_mut(width);
    let [mut above, mut here, mut below] = std::array::from_fn(|_| vec![0; width]);
    luma(rows.next().unwrap(), &mut above);
    let mut current = rows.next().unwrap();
    luma(current, &mut here);
    for next in rows {
        luma(next, &mut below);
        for x in 1..width - 1 {
            let y = here[x];
            if y < 0 {
                continue;
            }
            let (l, r, u, d) = (here[x - 1], here[x + 1], above[x], below[x]);
            let low = l.min(r).min(u).min(d).min(y);
            if low < 0 {
                continue;
            }
            let high = l.max(r).max(u).max(d).max(y);
            // Lift textured midtones, easing off near already sharp borders.
            // Limit overshoot at local extrema to avoid light or dark outlines.
            let limit = ((240 - (high - low)) / 8).clamp(0, 16);
            let detail = (4 * y - l - r - u - d) * 5 / 32;
            let delta = detail.clamp(-limit, limit).clamp(low - y - 7, high - y + 7);
            for c in &mut current[x][..3] {
                *c = (*c as i32 + delta).clamp(0, 255) as u8;
            }
        }
        std::mem::swap(&mut above, &mut here);
        std::mem::swap(&mut here, &mut below);
        current = next;
    }
}

#[cfg(test)]
mod tests {
    use super::sharpen;

    #[test]
    fn leaves_solid_colours_and_translucent_edges_untouched() {
        let mut pixels = [[53, 120, 201, 255]; 25];
        for alpha in [255, 0, 120, 254] {
            if alpha < 255 {
                pixels[12] = [241, 230, 215, alpha];
            }
            let before = pixels;
            sharpen(pixels.as_flattened_mut(), 5);
            assert_eq!(pixels, before);
        }
    }

    #[test]
    fn increases_fine_contrast_without_halos_on_hard_edges() {
        for (low, high) in [(80, 160), (4, 251)] {
            let mut pixels = [low, low, high, high]
                .repeat(5)
                .into_iter()
                .map(|v| [v, v, v, 255])
                .collect::<Vec<_>>();
            let before = pixels.clone();
            sharpen(pixels.as_flattened_mut(), 4);
            if low == 4 {
                assert_eq!(pixels, before);
            } else {
                for row in pixels.chunks_exact(4).skip(1).take(3) {
                    assert_eq!(row[1], [73, 73, 73, 255]);
                    assert_eq!(row[2], [167, 167, 167, 255]);
                }
            }
        }
    }
}
