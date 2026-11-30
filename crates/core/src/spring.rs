//! Đường cong lò xo tắt dần, xấp xỉ bằng các đoạn bậc ba để
//! `IDCompositionAnimation::AddCubic` chạy trên compositor (không vẽ từng khung).

#[derive(Clone, Copy, Debug)]
pub struct SpringSpec {
    pub damping_ratio: f64,
    pub duration_s: f64,
}

impl Default for SpringSpec {
    fn default() -> Self {
        Self { damping_ratio: 0.7, duration_s: 0.45 }
    }
}

/// Thứ tự trường khớp `AddCubic(beginOffset, constant, linear, quadratic, cubic)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CubicSegment {
    pub begin: f64,
    pub c0: f32,
    pub c1: f32,
    pub c2: f32,
    pub c3: f32,
}

struct Params {
    zeta: f64,
    omega: f64,
    omega_d: f64,
}

fn params(spec: SpringSpec) -> Params {
    let zeta = spec.damping_ratio;
    // Đạt sai số 2% tại `duration_s`.
    let omega = 4.6 / (zeta * spec.duration_s);
    Params { zeta, omega, omega_d: omega * (1.0 - zeta * zeta).sqrt() }
}

/// Phản hồi bậc thang x(t) (0 → 1) của lò xo tắt dần (ζ < 1).
pub fn spring_value(spec: SpringSpec, t: f64) -> f64 {
    let p = params(spec);
    let decay = (-p.zeta * p.omega * t).exp();
    1.0 - decay * ((p.omega_d * t).cos() + (p.zeta * p.omega / p.omega_d) * (p.omega_d * t).sin())
}

fn spring_velocity(spec: SpringSpec, t: f64) -> f64 {
    let p = params(spec);
    let decay = (-p.zeta * p.omega * t).exp();
    (p.omega / (1.0 - p.zeta * p.zeta).sqrt()) * decay * (p.omega_d * t).sin()
}

/// `n` đoạn Hermite đều trên `[0, duration]` + một đoạn giữ ở 1.
pub fn spring_segments(spec: SpringSpec, n: usize) -> Vec<CubicSegment> {
    let dur = spec.duration_s;
    let mut segs = Vec::with_capacity(n + 1);
    for i in 0..n {
        let t0 = dur * i as f64 / n as f64;
        let t1 = dur * (i + 1) as f64 / n as f64;
        let h = t1 - t0;
        let (p0, p1) = (spring_value(spec, t0), spring_value(spec, t1));
        let (m0, m1) = (spring_velocity(spec, t0), spring_velocity(spec, t1));
        let slope = (p1 - p0) / h;
        segs.push(CubicSegment {
            begin: t0,
            c0: p0 as f32,
            c1: m0 as f32,
            c2: ((3.0 * slope - 2.0 * m0 - m1) / h) as f32,
            c3: ((m0 + m1 - 2.0 * slope) / (h * h)) as f32,
        });
    }
    segs.push(CubicSegment { begin: dur, c0: 1.0, c1: 0.0, c2: 0.0, c3: 0.0 });
    segs
}

/// Giá trị tại `t` theo đúng cách compositor đánh giá: đoạn cuối có `begin ≤ t`.
pub fn eval_segments(segs: &[CubicSegment], t: f64) -> f64 {
    let Some(s) = segs.iter().rev().find(|s| s.begin <= t).or(segs.first()) else {
        return 0.0;
    };
    let u = t - s.begin;
    s.c0 as f64 + s.c1 as f64 * u + s.c2 as f64 * u * u + s.c3 as f64 * u * u * u
}

/// Đổi đường cong 0→1 thành `from`→`to`.
pub fn scale_segments(segs: &[CubicSegment], from: f32, to: f32) -> Vec<CubicSegment> {
    let d = to - from;
    segs.iter()
        .map(|s| CubicSegment { begin: s.begin, c0: from + s.c0 * d, c1: s.c1 * d, c2: s.c2 * d, c3: s.c3 * d })
        .collect()
}

/// Giá trị lò xo đi từ `from` tới `to` sau `t` giây (vẽ từng khung). `true` khi đã hết thời lượng:
/// khi đó trả về đúng `to` để trạng thái nghỉ thẳng hàng pixel.
pub fn spring_progress(spec: SpringSpec, from: f32, to: f32, t: f64) -> (f32, bool) {
    if t >= spec.duration_s {
        return (to, true);
    }
    let x = spring_value(spec, t.max(0.0)) as f32;
    (from + (to - from) * x, false)
}
