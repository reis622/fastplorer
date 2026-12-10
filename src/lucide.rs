//! Lucide simgeleri (ISC lisansı, bkz. README) için küçük SVG yol çözümleyici.
//! 24×24'lük ızgaradaki `d` yolları çizilebilir çoklu çizgilere (alt yol) çevrilir.
//! Desteklenen komutlar: M m L l H h V v C c A a Z z (Lucide'in kullandıkları).

/// Bir simge: yollar (`d` metni) ve dolu noktalar (cx, cy, r).
pub struct Glyph {
    pub paths: &'static [&'static str],
    pub dots: &'static [(f32, f32, f32)],
}

/// Lucide `move`: dört yönlü ok.
pub const MOVE: Glyph = Glyph {
    paths: &["M12 2v20", "m15 19-3 3-3-3", "m19 9 3 3-3 3", "M2 12h20", "m5 9-3 3 3 3", "m9 5 3-3 3 3"],
    dots: &[],
};

/// Lucide `grip`: 3×3 nokta.
pub const GRIP: Glyph = Glyph {
    paths: &[],
    dots: &[(12.0, 5.0, 1.0), (19.0, 5.0, 1.0), (5.0, 5.0, 1.0), (12.0, 12.0, 1.0), (19.0, 12.0, 1.0), (5.0, 12.0, 1.0), (12.0, 19.0, 1.0), (19.0, 19.0, 1.0), (5.0, 19.0, 1.0)],
};

/// Lucide `grip-vertical`: 2×3 nokta.
pub const GRIP_VERTICAL: Glyph = Glyph {
    paths: &[],
    dots: &[(9.0, 12.0, 1.0), (9.0, 5.0, 1.0), (9.0, 19.0, 1.0), (15.0, 12.0, 1.0), (15.0, 5.0, 1.0), (15.0, 19.0, 1.0)],
};

/// Lucide `hand-grab`: kapalı el.
pub const HAND_GRAB: Glyph = Glyph {
    paths: &[
        "M18 11.5V9a2 2 0 0 0-2-2a2 2 0 0 0-2 2v1.4",
        "M14 10V8a2 2 0 0 0-2-2a2 2 0 0 0-2 2v2",
        "M10 9.9V9a2 2 0 0 0-2-2a2 2 0 0 0-2 2v5",
        "M6 14a2 2 0 0 0-2-2a2 2 0 0 0-2 2",
        "M18 11a2 2 0 1 1 4 0v3a8 8 0 0 1-8 8h-2c-2.8 0-4.5-.86-5.99-2.34l-3.6-3.6a2 2 0 0 1 2.83-2.82L7 15",
    ],
    dots: &[],
};

type P = (f32, f32);

struct Tok<'a> {
    s: &'a [u8],
    i: usize,
}

impl Tok<'_> {
    fn skip(&mut self) {
        while self.i < self.s.len() && (self.s[self.i] == b' ' || self.s[self.i] == b',') {
            self.i += 1;
        }
    }
    fn cmd(&mut self) -> Option<u8> {
        self.skip();
        match self.s.get(self.i) {
            Some(c) if c.is_ascii_alphabetic() => {
                self.i += 1;
                Some(*c)
            }
            _ => None,
        }
    }
    fn more_nums(&mut self) -> bool {
        self.skip();
        self.s.get(self.i).is_some_and(|c| c.is_ascii_digit() || *c == b'-' || *c == b'.' || *c == b'+')
    }
    fn num(&mut self) -> f32 {
        self.skip();
        let st = self.i;
        if matches!(self.s.get(self.i), Some(b'-' | b'+')) {
            self.i += 1;
        }
        let mut dot = false;
        while let Some(&c) = self.s.get(self.i) {
            if c.is_ascii_digit() {
                self.i += 1;
            } else if c == b'.' && !dot {
                dot = true;
                self.i += 1;
            } else {
                break;
            }
        }
        std::str::from_utf8(&self.s[st..self.i]).ok().and_then(|t| t.parse().ok()).unwrap_or(0.0)
    }
    fn flag(&mut self) -> bool {
        self.num() != 0.0
    }
}

/// `r` = (rx, ry, x ekseni dönüşü derece), `flags` = (large-arc, sweep).
fn arc(out: &mut Vec<P>, p0: P, r: (f32, f32, f32), flags: (bool, bool), p1: P) {
    let ((rx, ry, rot_deg), (large, sweep)) = (r, flags);
    if (p0.0 - p1.0).abs() < 1e-6 && (p0.1 - p1.1).abs() < 1e-6 {
        return;
    }
    let (mut rx, mut ry) = (rx.abs(), ry.abs());
    if rx < 1e-6 || ry < 1e-6 {
        out.push(p1);
        return;
    }
    let phi = rot_deg.to_radians();
    let (sp, cp) = phi.sin_cos();
    let dx = (p0.0 - p1.0) / 2.0;
    let dy = (p0.1 - p1.1) / 2.0;
    let x1 = cp * dx + sp * dy;
    let y1 = -sp * dx + cp * dy;
    let lam = x1 * x1 / (rx * rx) + y1 * y1 / (ry * ry);
    if lam > 1.0 {
        let s = lam.sqrt();
        rx *= s;
        ry *= s;
    }
    let num = rx * rx * ry * ry - rx * rx * y1 * y1 - ry * ry * x1 * x1;
    let den = rx * rx * y1 * y1 + ry * ry * x1 * x1;
    let mut co = (num / den).max(0.0).sqrt();
    if large == sweep {
        co = -co;
    }
    let cxp = co * rx * y1 / ry;
    let cyp = -co * ry * x1 / rx;
    let cx = cp * cxp - sp * cyp + (p0.0 + p1.0) / 2.0;
    let cy = sp * cxp + cp * cyp + (p0.1 + p1.1) / 2.0;
    let ang = |ux: f32, uy: f32, vx: f32, vy: f32| (ux * vy - uy * vx).atan2(ux * vx + uy * vy);
    let th1 = ang(1.0, 0.0, (x1 - cxp) / rx, (y1 - cyp) / ry);
    let mut dth = ang((x1 - cxp) / rx, (y1 - cyp) / ry, (-x1 - cxp) / rx, (-y1 - cyp) / ry);
    if !sweep && dth > 0.0 {
        dth -= std::f32::consts::TAU;
    } else if sweep && dth < 0.0 {
        dth += std::f32::consts::TAU;
    }
    let n = ((dth.abs() / std::f32::consts::FRAC_PI_2 * 6.0).ceil() as usize).max(2);
    for k in 1..=n {
        let t = th1 + dth * k as f32 / n as f32;
        let (st, ct) = t.sin_cos();
        out.push((cp * rx * ct - sp * ry * st + cx, sp * rx * ct + cp * ry * st + cy));
    }
}

/// `d` metnini alt yollara çevirir (24 birimlik koordinatlar).
pub fn parse(d: &str) -> Vec<Vec<P>> {
    let mut t = Tok { s: d.as_bytes(), i: 0 };
    let mut subs: Vec<Vec<P>> = Vec::new();
    let mut cur: Vec<P> = Vec::new();
    let (mut x, mut y, mut sx, mut sy) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
    while let Some(c) = t.cmd() {
        let rel = c.is_ascii_lowercase();
        let (ox, oy) = if rel { (x, y) } else { (0.0, 0.0) };
        match c.to_ascii_uppercase() {
            b'Z' => {
                if !cur.is_empty() {
                    cur.push((sx, sy));
                    subs.push(std::mem::take(&mut cur));
                }
                x = sx;
                y = sy;
            }
            mut op => {
                let mut first = true;
                while first || t.more_nums() {
                    first = false;
                    let (ox, oy) = if rel { (x, y) } else { (ox, oy) };
                    match op {
                        b'M' | b'L' => {
                            let (nx, ny) = (ox + t.num(), oy + t.num());
                            if op == b'M' {
                                if cur.len() > 1 {
                                    subs.push(std::mem::take(&mut cur));
                                } else {
                                    cur.clear();
                                }
                                sx = nx;
                                sy = ny;
                                op = b'L'; // ardışık çiftler çizgi
                            }
                            cur.push((nx, ny));
                            x = nx;
                            y = ny;
                        }
                        b'H' => {
                            x = if rel { x + t.num() } else { t.num() };
                            cur.push((x, y));
                        }
                        b'V' => {
                            y = if rel { y + t.num() } else { t.num() };
                            cur.push((x, y));
                        }
                        b'C' => {
                            let p1 = (ox + t.num(), oy + t.num());
                            let p2 = (ox + t.num(), oy + t.num());
                            let p3 = (ox + t.num(), oy + t.num());
                            let p0 = (x, y);
                            for k in 1..=12 {
                                let u = k as f32 / 12.0;
                                let v = 1.0 - u;
                                let f = |a: f32, b: f32, c: f32, d: f32| v * v * v * a + 3.0 * v * v * u * b + 3.0 * v * u * u * c + u * u * u * d;
                                cur.push((f(p0.0, p1.0, p2.0, p3.0), f(p0.1, p1.1, p2.1, p3.1)));
                            }
                            x = p3.0;
                            y = p3.1;
                        }
                        b'A' => {
                            let (rx, ry, rot) = (t.num(), t.num(), t.num());
                            let (large, sweep) = (t.flag(), t.flag());
                            let p1 = (ox + t.num(), oy + t.num());
                            arc(&mut cur, (x, y), (rx, ry, rot), (large, sweep), p1);
                            x = p1.0;
                            y = p1.1;
                        }
                        _ => return subs,
                    }
                }
            }
        }
    }
    if cur.len() > 1 {
        subs.push(cur);
    }
    subs
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn move_has_six_simple_subpaths() {
        let all: Vec<_> = MOVE.paths.iter().flat_map(|d| parse(d)).collect();
        assert_eq!(all.len(), 6);
        assert_eq!(all[0], vec![(12.0, 2.0), (12.0, 22.0)]);
        assert_eq!(all[3], vec![(2.0, 12.0), (22.0, 12.0)]);
        // m15 19-3 3-3-3 : 15,19 → 12,22 → 9,19
        assert_eq!(all[1], vec![(15.0, 19.0), (12.0, 22.0), (9.0, 19.0)]);
    }

    #[test]
    fn arcs_land_on_their_end_points_and_stay_in_the_grid() {
        for g in [&MOVE, &HAND_GRAB] {
            for d in g.paths {
                for sub in parse(d) {
                    assert!(sub.len() >= 2);
                    for (x, y) in sub {
                        assert!(x.is_finite() && y.is_finite() && (-0.5..=24.5).contains(&x) && (-0.5..=24.5).contains(&y), "{d}: {x},{y}");
                    }
                }
            }
        }
        // yarım daire yayı: M6 12 a6 6 0 0 1 12 0 → (12,6) tepesinden geçer, (18,12)'de biter
        let s = &parse("M6 12a6 6 0 0 1 12 0")[0];
        let last = s.last().unwrap();
        assert!((last.0 - 18.0).abs() < 1e-3 && (last.1 - 12.0).abs() < 1e-3);
        assert!(s.iter().any(|p| (p.1 - 6.0).abs() < 0.05), "yay yukarı doğru çıkmalı (sweep=1)");
    }

    #[test]
    fn compact_numbers_parse() {
        let s = &parse("M18 11.5V9a2 2 0 0 0-2-2")[0];
        assert_eq!(s[0], (18.0, 11.5));
        assert_eq!(s[1], (18.0, 9.0));
        let e = s.last().unwrap();
        assert!((e.0 - 16.0).abs() < 1e-3 && (e.1 - 7.0).abs() < 1e-3);
    }
}
