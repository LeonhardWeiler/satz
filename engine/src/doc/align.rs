use super::{Doc, MAX_LENGTH, MM, NodeKind, Res, check_frame, num, union, value, within};
use crate::geom;
use loro::{TreeID, TreeParentId};
use serde::Deserialize;

#[cfg_attr(test, derive(ts_rs::TS))]
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Alignment {
    Left,
    Center,
    Right,
    Top,
    Middle,
    Bottom,
    DistributeX,
    DistributeY,
    Tidy,
}

impl Alignment {
    pub const fn least(self) -> usize {
        match self {
            Alignment::Tidy => 2,
            Alignment::DistributeX | Alignment::DistributeY => 3,
            _ => 1,
        }
    }
}

type Moves = Vec<(TreeID, [f64; 4])>;

fn centre(b: [f64; 4], axis: usize) -> f64 {
    b[axis] + b[axis + 2] / 2.0
}

fn spread(nodes: &[(TreeID, [f64; 4])], to: [f64; 4], axis: usize) -> Moves {
    let mut s = nodes.to_vec();
    s.sort_by(|a, b| centre(a.1, axis).total_cmp(&centre(b.1, axis)));
    let total: f64 = s.iter().map(|n| n.1[axis + 2]).sum();
    let gap = (to[axis + 2] - total) / (s.len() - 1) as f64;
    let mut at = to[axis];
    s.into_iter()
        .map(|(id, mut b)| {
            b[axis] = at;
            at += b[axis + 2] + gap;
            (id, b)
        })
        .collect()
}

fn tidy(nodes: &[(TreeID, [f64; 4])], to: [f64; 4]) -> Moves {
    let mut s = nodes.to_vec();
    s.sort_by(|a, b| centre(a.1, 1).total_cmp(&centre(b.1, 1)));
    let mut rows: Vec<Vec<(TreeID, [f64; 4])>> = Vec::new();
    for n in s {
        match rows.last_mut() {
            Some(row)
                if centre(n.1, 1)
                    < row.iter().map(|r| r.1[1] + r.1[3]).fold(f64::MIN, f64::max) =>
            {
                row.push(n);
            }
            _ => rows.push(vec![n]),
        }
    }
    for row in &mut rows {
        row.sort_by(|a, b| a.1[0].total_cmp(&b.1[0]));
    }
    let most = |i: usize| nodes.iter().map(|n| n.1[i]).fold(f64::MIN, f64::max);
    let (cw, rh) = (most(2), most(3));
    let gap = rows
        .iter()
        .flat_map(|row| row.windows(2).map(|p| p[1].1[0] - p[0].1[0] - p[0].1[2]))
        .filter(|&g| g > 0.0)
        .reduce(f64::min)
        .unwrap_or(5.0 * MM);
    rows.iter()
        .enumerate()
        .flat_map(|(r, row)| {
            row.iter().enumerate().map(move |(c, &(id, [.., w, h]))| {
                let x = to[0] + c as f64 * (cw + gap);
                let y = to[1] + r as f64 * (rh + gap);
                (id, [x, y, w, h])
            })
        })
        .collect()
}

impl Doc {
    fn frame_around(&self, id: TreeID) -> Option<TreeID> {
        let mut at = id;
        while let Some(TreeParentId::Node(p)) = self.tree.parent(at) {
            match self.kind(p) {
                Some(NodeKind::Group) => at = p,
                Some(NodeKind::Frame) => return Some(p),
                _ => return None,
            }
        }
        None
    }

    fn seen(&self, id: TreeID) -> [f64; 4] {
        if self.kind(id) == Some(NodeKind::Group) {
            return union(self.children(id).into_iter().map(|c| self.seen(c)));
        }
        self.outer(id)
    }

    fn sheet_size(&self, mut id: TreeID) -> [f64; 2] {
        while let Some(TreeParentId::Node(p)) = self.tree.parent(id) {
            id = p;
        }
        let m = self.meta(id);
        [num(&m, "width"), num(&m, "height")]
    }

    pub(super) fn align(&self, ids: &[String], how: Alignment) -> Res<Vec<String>> {
        let mut layers = Vec::new();
        for id in ids {
            let n = self.layer(id)?;
            let locked = value(&self.meta(n), "locked").and_then(|v| v.into_bool().ok());
            if locked != Some(true) && !self.is_cell(n) {
                layers.push(n);
            }
        }
        let Some(&first) = layers.first() else {
            return Ok(vec![]);
        };
        let places = self.places();
        let nodes: Moves = layers
            .into_iter()
            .map(|n| {
                let [x, y, w, h] = self.seen(n);
                (n, [x + self.apart(&places, n, first), y, w, h])
            })
            .collect();
        if nodes.len() < how.least() {
            return Ok(vec![]);
        }
        let to = if nodes.len() > 1 {
            union(nodes.iter().map(|n| n.1))
        } else if let Some(f) = self.frame_around(first) {
            self.seen(f)
        } else {
            let [w, h] = self.sheet_size(first);
            [0.0, 0.0, w, h]
        };
        let moves = match how {
            Alignment::DistributeX => spread(&nodes, to, 0),
            Alignment::DistributeY => spread(&nodes, to, 1),
            Alignment::Tidy => tidy(&nodes, to),
            _ => nodes
                .iter()
                .map(|&(id, [x, y, w, h])| {
                    let x = match how {
                        Alignment::Left => to[0],
                        Alignment::Center => to[0] + (to[2] - w) / 2.0,
                        Alignment::Right => to[0] + to[2] - w,
                        _ => x,
                    };
                    let y = match how {
                        Alignment::Top => to[1],
                        Alignment::Middle => to[1] + (to[3] - h) / 2.0,
                        Alignment::Bottom => to[1] + to[3] - h,
                        _ => y,
                    };
                    (id, [x, y, w, h])
                })
                .collect(),
        };
        let mut frames = Moves::new();
        for (id, to) in moves {
            let Some((_, was)) = nodes.iter().find(|n| n.0 == id) else { continue };
            let d = [to[0] - was[0], to[1] - was[1]];
            if d.iter().all(|d| d.abs() < 1e-9) {
                continue;
            }
            let [a, b, c, e, ..] = match self.tree.parent(id) {
                Some(TreeParentId::Node(p)) => geom::invert(self.turn(p)),
                _ => geom::rotation(0.0, [0.0; 4]),
            };
            let [dx, dy] = geom::apply([a, b, c, e, 0.0, 0.0], d);
            let [x, y, w, h] = self.bounds(id);
            let frame = [x + dx, y + dy, w, h];
            check_frame(frame)?;
            frames.push((id, frame));
        }
        for (id, [x, y, w, h]) in frames {
            self.reframe(&id.to_string(), x, y, w, h, false)?;
        }
        Ok(vec![])
    }
}

impl Doc {
    pub(super) fn space(&self, ids: &[String], vertical: bool, gap: f64) -> Res<Vec<String>> {
        within(Some(gap), 0.0, MAX_LENGTH, "gap")?;
        let nodes = ids
            .iter()
            .map(|id| self.layer(id).map(|n| (n, self.bounds(n))))
            .collect::<Res<Vec<_>>>()?;
        let k = usize::from(vertical);
        let mut at = nodes.first().map_or(0.0, |n| n.1[k]);
        let mut moves = Vec::new();
        for (id, b) in nodes.into_iter().filter(|n| !self.is_cell(n.0)) {
            if b[k] != at {
                let mut to = b;
                to[k] = at;
                check_frame(to)?;
                moves.push((id, to));
            }
            at += b[k + 2] + gap;
        }
        for (id, [x, y, w, h]) in moves {
            self.reframe(&id.to_string(), x, y, w, h, false)?;
        }
        Ok(vec![])
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{children, create, empty, frame, page, set};
    use super::super::{Command, NewKind, Props};
    use super::*;

    fn rects(d: &mut Doc, p: &str) -> Vec<String> {
        (0..4)
            .map(|i| {
                let i = f64::from(i);
                create(
                    d,
                    p,
                    NewKind::Rect,
                    [10.0 + i * 40.0, 10.0 + i * 15.0, 20.0 + i * 5.0, 20.0],
                )
            })
            .collect()
    }

    fn frames(d: &Doc, ids: &[String]) -> Vec<[f64; 4]> {
        let pg = page(d);
        ids.iter().map(|id| frame(pg.children.iter().find(|n| &n.id == id).unwrap())).collect()
    }

    fn align(d: &mut Doc, ids: &[String], how: Alignment) {
        d.apply(Command::Align { ids: ids.to_vec(), how }).unwrap();
    }

    #[test]
    fn spacing_lines_layers_up_from_the_first_with_the_gap_between() {
        let (mut d, p) = empty();
        let ids = rects(&mut d, &p);
        let space =
            |d: &mut Doc, gap| d.apply(Command::Space { ids: ids.clone(), vertical: false, gap });
        space(&mut d, 4.0).unwrap();
        let xs: Vec<f64> = frames(&d, &ids).iter().map(|f| f[0]).collect();
        assert_eq!(xs, [10.0, 34.0, 63.0, 97.0]);
        assert!(space(&mut d, -1.0).is_err());
        assert!(space(&mut d, f64::NAN).is_err());
    }

    #[test]
    fn layers_align_to_their_bounds_and_one_layer_to_the_page() {
        let (mut d, p) = empty();
        let ids = rects(&mut d, &p);
        align(&mut d, &ids, Alignment::Left);
        assert!(frames(&d, &ids).iter().all(|f| f[0] == 10.0));
        align(&mut d, &ids, Alignment::Bottom);
        assert!(frames(&d, &ids).iter().all(|f| f[1] + f[3] == 75.0));
        let width = page(&d).width;
        align(&mut d, &ids[..1], Alignment::Right);
        assert_eq!(frames(&d, &ids)[0][0], width - 20.0);
    }

    #[test]
    fn turned_layers_and_layers_across_a_spread_align_by_the_edges_they_show() {
        let (mut d, p1) = empty();
        let quarter = || Props { rotation: Some(90.0), ..Props::default() };
        let r = create(&mut d, &p1, NewKind::Rect, [100.0, 100.0, 100.0, 10.0]);
        set(&mut d, &r, quarter());
        let plain = create(&mut d, &p1, NewKind::Rect, [50.0, 0.0, 20.0, 20.0]);
        align(&mut d, &[r.clone(), plain.clone()], Alignment::Left);
        let left = |d: &Doc, i: usize, id: &str| {
            d.snapshot().pages[i].children.iter().find(|n| n.id == id).unwrap().bounds[0]
        };
        assert!((left(&d, 0, &r) - 50.0).abs() < 1e-9);
        assert!((left(&d, 0, &plain) - 50.0).abs() < 1e-9);

        let f = create(&mut d, &p1, NewKind::Frame, [100.0, 100.0, 60.0, 40.0]);
        let inner = create(&mut d, &f, NewKind::Rect, [110.0, 110.0, 10.0, 10.0]);
        set(&mut d, &f, quarter());
        align(&mut d, std::slice::from_ref(&inner), Alignment::Top);
        let s = d.snapshot();
        let f = s.pages[0].children.iter().find(|n| n.id == f).unwrap();
        assert!((children(f)[0].bounds[1] - f.bounds[1]).abs() < 1e-9);

        let [p2, p3] = [0, 1].map(|_| d.apply(Command::AddPage { after: None }).unwrap().remove(0));
        let a = create(&mut d, &p2, NewKind::Rect, [50.0, 0.0, 20.0, 20.0]);
        let b = create(&mut d, &p3, NewKind::Rect, [50.0, 0.0, 20.0, 20.0]);
        align(&mut d, &[b.clone(), a.clone()], Alignment::Left);
        let width = d.snapshot().pages[1].width;
        assert!((left(&d, 1, &a) - 50.0).abs() < 1e-9);
        assert!((left(&d, 2, &b) - (50.0 - width)).abs() < 1e-9);
    }

    #[test]
    fn distributing_spaces_the_layers_evenly_and_needs_three() {
        let (mut d, p) = empty();
        let ids = rects(&mut d, &p);
        let before = frames(&d, &ids);
        align(&mut d, &ids[..2], Alignment::DistributeX);
        assert_eq!(frames(&d, &ids), before);
        d.apply(Command::SetFrame {
            id: ids[1].clone(),
            x: 30.0,
            y: 25.0,
            w: 25.0,
            h: 20.0,
            crop: false,
        })
        .unwrap();
        align(&mut d, &ids, Alignment::DistributeX);
        let f = frames(&d, &ids);
        let gaps: Vec<f64> = f.windows(2).map(|p| p[1][0] - p[0][0] - p[0][2]).collect();
        assert!(gaps.iter().all(|g| (g - gaps[0]).abs() < 1e-9), "{gaps:?}");
        assert_eq!(f[0][0], 10.0);
        assert_eq!(f[3][0] + f[3][2], before[3][0] + before[3][2]);
    }

    #[test]
    fn tidying_puts_the_layers_on_a_grid_with_the_smallest_gap() {
        let (mut d, p) = empty();
        let ids = rects(&mut d, &p);
        align(&mut d, &ids, Alignment::Middle);
        align(&mut d, &ids, Alignment::Tidy);
        let f = frames(&d, &ids);
        let ys: Vec<f64> = f.iter().map(|f| f[1]).collect();
        assert!(ys.iter().all(|&y| y == ys[0]));
        let xs: Vec<f64> = f.iter().map(|f| f[0]).collect();
        let step = xs[1] - xs[0];
        assert!(xs.windows(2).all(|p| (p[1] - p[0] - step).abs() < 1e-9));
        assert_eq!(step, 35.0 + 10.0);
    }

    #[test]
    fn a_locked_layer_stays_and_the_rest_moves_as_one_undo_step() {
        let (mut d, p) = empty();
        let ids = rects(&mut d, &p);
        set(&mut d, &ids[1], Props { locked: Some(true), ..Props::default() });
        let before = frames(&d, &ids);
        align(&mut d, &ids, Alignment::Left);
        let f = frames(&d, &ids);
        assert_eq!(f[1], before[1]);
        assert!(f.iter().enumerate().all(|(i, f)| i == 1 || f[0] == 10.0));
        d.apply(Command::Undo).unwrap();
        assert_eq!(frames(&d, &ids), before);
    }

    #[test]
    fn one_layer_in_a_frame_aligns_to_the_frame() {
        let (mut d, p) = empty();
        let f = create(&mut d, &p, NewKind::Frame, [100.0, 100.0, 200.0, 100.0]);
        let r = create(&mut d, &f, NewKind::Rect, [120.0, 110.0, 20.0, 20.0]);
        align(&mut d, std::slice::from_ref(&r), Alignment::Right);
        align(&mut d, std::slice::from_ref(&r), Alignment::Bottom);
        let pg = page(&d);
        let frame = pg.children.iter().find(|n| n.id == f).unwrap();
        let n = children(frame).iter().find(|n| n.id == r).unwrap();
        assert_eq!([n.x, n.y], [280.0, 180.0]);
    }
}
