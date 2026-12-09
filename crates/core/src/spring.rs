//! Đường cong lò xo tắt dần cho hiệu ứng của island (tính theo từng khung, `spring_progress`).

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

/// Từ phần này của thời lượng, độ lệch còn lại của lò xo tan dần về 0.
const SETTLE_FROM: f64 = 0.7;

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

/// Giá trị lò xo đi từ `from` tới `to` sau `t` giây (vẽ từng khung). `true` khi đã hết thời lượng:
/// khi đó trả về đúng `to` để trạng thái nghỉ thẳng hàng pixel.
pub fn spring_progress(spec: SpringSpec, from: f32, to: f32, t: f64) -> (f32, bool) {
    if t >= spec.duration_s {
        return (to, true);
    }
    let x = spring_value(spec, t.max(0.0));
    // Lò xo chưa dừng hẳn ở `duration_s`: phần dư tan dần trong 30% cuối để khung cuối không nhảy.
    let u = ((t / spec.duration_s - SETTLE_FROM) / (1.0 - SETTLE_FROM)).max(0.0).min(1.0);
    let rest = 1.0 - u * u * (3.0 - 2.0 * u);
    (from + (to - from) * (1.0 + (x - 1.0) * rest) as f32, false)
}
