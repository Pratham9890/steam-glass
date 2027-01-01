//! Small sums with rectangles.

use windows::Win32::Foundation::RECT;

pub fn clipped(r: RECT, limit: RECT) -> Option<RECT> {
    let p = RECT { left: r.left.max(limit.left), top: r.top.max(limit.top), right: r.right.min(limit.right), bottom: r.bottom.min(limit.bottom) };
    (p.left < p.right && p.top < p.bottom).then_some(p)
}

pub fn covers(r: RECT, part: RECT) -> bool {
    r.left <= part.left && r.top <= part.top && r.right >= part.right && r.bottom >= part.bottom
}

pub fn grown(r: RECT, by: i32) -> RECT {
    RECT { left: r.left - by, top: r.top - by, right: r.right + by, bottom: r.bottom + by }
}

pub fn moved(r: RECT, x: i32, y: i32) -> RECT {
    RECT { left: r.left + x, top: r.top + y, right: r.right + x, bottom: r.bottom + y }
}

/// The smallest one around all of them.
pub fn around(all: &[RECT]) -> Option<RECT> {
    all.iter().copied().reduce(|a, r| RECT { left: a.left.min(r.left), top: a.top.min(r.top), right: a.right.max(r.right), bottom: a.bottom.max(r.bottom) })
}

/// What is left of some parts without the others.
pub fn without(parts: Vec<RECT>, holes: &[RECT]) -> Vec<RECT> {
    holes.iter().fold(parts, |parts, h| {
        let mut out = Vec::with_capacity(parts.len() + 3);
        for r in parts {
            let Some(c) = clipped(r, *h) else {
                out.push(r);
                continue;
            };
            let sides = [
                RECT { bottom: c.top, ..r },
                RECT { top: c.bottom, ..r },
                RECT { top: c.top, bottom: c.bottom, right: c.left, ..r },
                RECT { top: c.top, bottom: c.bottom, left: c.right, ..r },
            ];
            out.extend(sides.into_iter().filter(|r| r.left < r.right && r.top < r.bottom));
        }
        out
    })
}

/// Cuts `r` into tiles of at most `size`.
pub fn tiles(r: RECT, size: i32, out: &mut Vec<RECT>) {
    let mut y = r.top;
    while y < r.bottom {
        let mut x = r.left;
        while x < r.right {
            out.push(RECT { left: x, top: y, right: (x + size).min(r.right), bottom: (y + size).min(r.bottom) });
            x += size;
        }
        y += size;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn size(all: &[RECT]) -> i32 {
        all.iter().map(|r| (r.right - r.left) * (r.bottom - r.top)).sum()
    }
    const ALL: RECT = RECT { left: 0, top: 0, right: 100, bottom: 80 };

    #[test]
    fn what_lies_in_front_is_left_out() {
        let hole = RECT { left: 20, top: 10, right: 60, bottom: 30 };
        let rest = without(vec![ALL], &[hole]);
        assert_eq!(size(&rest), 100 * 80 - 40 * 20);
        assert!(rest.iter().all(|r| clipped(*r, hole).is_none()));
        // Two that overlap are not counted twice.
        let other = RECT { left: 50, top: 20, right: 120, bottom: 40 };
        assert_eq!(size(&without(vec![ALL], &[hole, other])), 100 * 80 - 40 * 20 - 50 * 20 + 10 * 10);
        assert!(without(vec![hole], &[ALL]).is_empty());
    }

    #[test]
    fn tiles_fill_a_part_exactly() {
        let mut t = Vec::new();
        tiles(ALL, 32, &mut t);
        assert_eq!((t.len(), size(&t)), (12, 100 * 80));
        assert_eq!(around(&t), Some(ALL));
    }
}
