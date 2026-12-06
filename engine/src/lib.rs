use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GridSlice {
    pub index: usize,
    pub values: Vec<f64>,
}

/// Limpia valores NaN en una fila mediante interpolación lineal si el hueco <= max_gap.
pub fn interpolate_nan_row(row: &[f64], max_gap: usize) -> Vec<f64> {
    let mut out = row.to_vec();
    let n = out.len();
    let mut i = 0;

    while i < n {
        if out[i].is_nan() {
            let start = i;
            while i < n && out[i].is_nan() {
                i += 1;
            }
            let gap = i - start;
            if gap <= max_gap && start > 0 && i < n {
                let left = out[start - 1];
                let right = out[i];
                let step = (right - left) / ((gap + 1) as f64);
                for (offset, item) in out[start..i].iter_mut().enumerate() {
                    *item = left + step * ((offset + 1) as f64);
                }
            }
        } else {
            i += 1;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::interpolate_nan_row;

    #[test]
    fn interpolates_small_gap() {
        let input = vec![10.0, f64::NAN, f64::NAN, 16.0];
        let result = interpolate_nan_row(&input, 3);
        assert!((result[1] - 12.0).abs() < 1e-9);
        assert!((result[2] - 14.0).abs() < 1e-9);
    }

    #[test]
    fn leaves_large_gap_untouched() {
        let input = vec![10.0, f64::NAN, f64::NAN, 16.0];
        let result = interpolate_nan_row(&input, 1);
        assert!(result[1].is_nan());
    }
}
