use tauri::{PhysicalPosition, PhysicalSize};

type Point = PhysicalPosition<i32>;
type Size = PhysicalSize<u32>;
type Area = (Point, Size);

pub fn clamp_to_area(p: Point, s: Size, a: Area) -> Point {
    let max_x = a.0.x + a.1.width.saturating_sub(s.width) as i32;
    let max_y = a.0.y + a.1.height.saturating_sub(s.height) as i32;
    Point::new(p.x.clamp(a.0.x, max_x), p.y.clamp(a.0.y, max_y))
}

pub fn clamp_to_displays(p: Point, s: Size, areas: &[Area], anchor: Option<Point>) -> Point {
    let right = p.x + s.width as i32;
    let bottom = p.y + s.height as i32;
    if areas.iter().any(|&(o, a)| p.x >= o.x && p.y >= o.y
        && right <= o.x + a.width as i32 && bottom <= o.y + a.height as i32) {
        return p;
    }

    // At a shared edge the window may straddle two work areas, but it may
    // not cover a gap, a staggered corner, or a reserved taskbar strip.
    let mut cuts = vec![p.x, right];
    for &(o, a) in areas {
        cuts.push(o.x.clamp(p.x, right));
        cuts.push((o.x + a.width as i32).clamp(p.x, right));
    }
    cuts.sort_unstable();
    cuts.dedup();
    if cuts.windows(2).all(|x| {
        let mut rows: Vec<_> = areas.iter().filter_map(|&(o, a)| {
            (o.x <= x[0] && o.x + a.width as i32 >= x[1])
                .then_some((o.y, o.y + a.height as i32))
        }).collect();
        rows.sort_unstable();
        let mut covered = p.y;
        for (top, lower) in rows {
            if top > covered { break; }
            covered = covered.max(lower);
            if covered >= bottom { return true; }
        }
        false
    }) {
        return p;
    }

    // At dead edges keep the current screen rather than jumping to a
    // taller neighbor. Valid cross-screen moves above remain unrestricted.
    if let Some(q) = anchor {
        if let Some(&a) = areas.iter().find(|&&(o, a)| {
            a.width >= s.width && a.height >= s.height &&
            q.x >= o.x && q.x < o.x + a.width as i32 &&
            q.y >= o.y && q.y < o.y + a.height as i32
        }) {
            return clamp_to_area(p, s, a);
        }
    }
    let fit_exists = areas.iter().any(|&(_, a)| a.width >= s.width && a.height >= s.height);
    areas.iter().filter(|&&(_, a)| !fit_exists || (a.width >= s.width && a.height >= s.height))
        .map(|&a| clamp_to_area(p, s, a))
        .min_by_key(|q| {
            let dx = i64::from(p.x) - i64::from(q.x);
            let dy = i64::from(p.y) - i64::from(q.y);
            dx * dx + dy * dy
        })
        .unwrap_or(p)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn walks_both_ways_across_shared_edges() {
        let s = Size::new(300, 200);
        let left = (Point::new(-1280, 100), Size::new(1280, 900));
        let right = (Point::new(0, 0), Size::new(1920, 1040));
        let below = (Point::new(0, 1040), Size::new(1920, 900));
        for x in -400..100 {
            let p = Point::new(x, 310);
            assert_eq!(clamp_to_displays(p, s, &[left, right], None), p);
        }
        for y in 800..1080 {
            let p = Point::new(300, y);
            assert_eq!(clamp_to_displays(p, s, &[right, below], None), p);
        }
    }

    #[test]
    fn clamps_only_at_outer_edges_and_uncovered_regions() {
        let s = Size::new(300, 200);
        let left = (Point::new(-1280, 100), Size::new(1280, 900));
        let right = (Point::new(0, 0), Size::new(1920, 1040));
        assert_eq!(clamp_to_displays(Point::new(-1450, 40), s, &[left, right], None), Point::new(-1280, 100));
        assert_eq!(clamp_to_displays(Point::new(2500, 1200), s, &[left, right], None), Point::new(1620, 840));
        let short = (Point::new(0, 0), Size::new(1920, 600));
        let past_bottom = Point::new(40, 800);
        assert_eq!(clamp_to_displays(past_bottom, s, &[left, short], Some(Point::new(100, 300))), Point::new(40, 400));
        assert_eq!(clamp_to_displays(Point::new(40, 320), s, &[left, short], Some(Point::new(-400, 430))), Point::new(40, 320));
        let corner = Point::new(-170, 20);
        assert_ne!(clamp_to_displays(corner, s, &[left, right], None), corner);
        let separated = (Point::new(40, 0), right.1);
        let gap = Point::new(-120, 350);
        assert_ne!(clamp_to_displays(gap, s, &[left, separated], None), gap);
        assert_eq!(clamp_to_displays(Point::new(-800, 110), s, &[right], None), Point::new(0, 110));
    }
}
