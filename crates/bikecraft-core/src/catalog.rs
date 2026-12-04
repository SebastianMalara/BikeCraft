use crate::{models::Tube, CoreError, CoreResult, Resources};
use serde_json::{json, Value};

pub fn trimmed_profile(
    tube: &Tube,
    length: f64,
    trim_start: f64,
    reverse: bool,
) -> CoreResult<Vec<(f64, f64)>> {
    tube.validate()?;
    if !length.is_finite() || !trim_start.is_finite() || length <= 0. || trim_start < 0. {
        return Err(CoreError::geometry("Invalid cut length/trim"));
    }
    let end = trim_start + length;
    if !end.is_finite() || end > tube.length + 1e-8 {
        return Err(CoreError::geometry("Tube stock is too short for this cut"));
    }
    let [l1, t1, lc, t2, _] = tube.lengths;
    let [a, b, c] = tube.thickness;
    let mut stations = vec![
        (0., a),
        (l1, a),
        (l1 + t1, b),
        (l1 + t1 + lc, b),
        (l1 + t1 + lc + t2, c),
        (tube.length, c),
    ];
    if stations
        .iter()
        .any(|(x, t)| !x.is_finite() || !t.is_finite())
    {
        return Err(CoreError::geometry("Tube stations must be finite"));
    }
    if reverse {
        for s in &mut stations {
            s.0 = tube.length - s.0;
        }
        stations.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    }
    let at = |x: f64| {
        for pair in stations.windows(2) {
            let (a, ta) = pair[0];
            let (b, tb) = pair[1];
            if a <= x && x <= b && b > a {
                return ta + (tb - ta) * (x - a) / (b - a);
            }
        }
        stations.last().unwrap().1
    };
    let mut result = vec![(0., at(trim_start))];
    result.extend(
        stations
            .iter()
            .filter(|(x, _)| trim_start < *x && *x < end)
            .map(|(x, t)| (x - trim_start, *t)),
    );
    result.push((length, at(end)));
    if result.iter().any(|(x, t)| !x.is_finite() || !t.is_finite()) {
        return Err(CoreError::geometry("Tube profile must be finite"));
    }
    Ok(result)
}
pub fn tube_volume(tube: &Tube, profile: &[(f64, f64)]) -> CoreResult<f64> {
    if !tube.od.is_finite()
        || profile
            .iter()
            .any(|(x, t)| !x.is_finite() || !t.is_finite())
    {
        return Err(CoreError::geometry("Tube volume inputs must be finite"));
    }
    let r = tube.od / 2.;
    let volume: f64 = profile
        .windows(2)
        .map(|p| {
            let (x, a) = p[0];
            let (y, b) = p[1];
            std::f64::consts::PI
                * (r * r - ((r - a).powi(2) + (r - a) * (r - b) + (r - b).powi(2)) / 3.)
                * (y - x)
        })
        .sum();
    if !volume.is_finite() {
        return Err(CoreError::geometry("Tube volume must be finite"));
    }
    Ok(volume)
}
pub fn cut(
    code: &str,
    length: f64,
    trim_start: f64,
    reverse: bool,
    resources: &Resources,
) -> CoreResult<Value> {
    let tube = resources.tube(code)?;
    let profile = trimmed_profile(tube, length, trim_start, reverse)?;
    let volume = tube_volume(tube, &profile)?;
    Ok(
        json!({"tube":tube,"profile_mm":profile,"volume_mm3":volume,"trim_end_mm":tube.length-trim_start-length}),
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn constant_wall_volume_and_reverse() {
        let t = Tube {
            code: "x".into(),
            family: "x".into(),
            od: 20.,
            length: 100.,
            thickness: [1., 1., 1.],
            lengths: [20., 10., 40., 10., 20.],
            source_id: "s".into(),
            source_page: Some(1),
            transition_model: "linear_assumption".into(),
        };
        let p = trimmed_profile(&t, 50., 10., true).unwrap();
        assert!((tube_volume(&t, &p).unwrap() - std::f64::consts::PI * 19. * 50.).abs() < 1e-8);
        assert!(trimmed_profile(&t, 100., 1., false).is_err());
    }

    #[test]
    fn reverse_clips_and_interpolates_transitions() {
        let t = Tube {
            code: "x".into(),
            family: "x".into(),
            od: 20.,
            length: 100.,
            thickness: [1., 0.5, 2.],
            lengths: [20., 10., 40., 10., 20.],
            source_id: "s".into(),
            source_page: Some(1),
            transition_model: "linear_assumption".into(),
        };
        assert_eq!(
            trimmed_profile(&t, 50., 25., true).unwrap(),
            vec![(0., 1.25), (5., 0.5), (45., 0.5), (50., 0.75)]
        );
    }

    #[test]
    fn huge_finite_tubes_cannot_emit_nonfinite_results() {
        let t = Tube {
            code: "x".into(),
            family: "x".into(),
            od: 1e308,
            length: 100.,
            thickness: [1., 1., 1.],
            lengths: [20., 10., 40., 10., 20.],
            source_id: "s".into(),
            source_page: Some(1),
            transition_model: "linear_assumption".into(),
        };
        let resources = Resources {
            tubes: vec![t.clone()],
            drivetrain_components: Default::default(),
        };
        assert!(cut("x", 50., 0., false, &resources).is_err());
        assert!(tube_volume(&t, &[(0., 1.), (50., 1.)]).is_err());
        assert!(trimmed_profile(&t, 1e308, 1e308, false).is_err());
        let transition = Tube {
            od: 1e152,
            length: 1e200,
            thickness: [1e150, 2e150, 1e150],
            lengths: [0., 1e200, 0., 0., 0.],
            ..t
        };
        assert!(trimmed_profile(&transition, 1e199, 5e199, false).is_err());
    }
}
