use super::{Doc, MAX_LENGTH, NodeKind, Res, check_frame, num, typed, within};
use crate::display_list::{LINE, MOVE};
use crate::error::err;
use crate::geom::{self, Shape};
use loro::{TreeID, TreeParentId};

enum Turned {
    Line(TreeID, Vec<f32>),
    Frame(TreeID, f64, [f64; 4]),
}

impl Doc {
    fn line_ends(&self, id: TreeID) -> Option<[[f64; 2]; 2]> {
        if self.kind(id) != Some(NodeKind::Shape) {
            return None;
        }
        match typed(self.meta(id).get_value()).ok()? {
            Shape::Path { path, .. } if path.len() == 6 => {
                let [x, y, w, h] = self.bounds(id);
                let at = |u: f32, v: f32| [x + f64::from(u) * w, y + f64::from(v) * h];
                Some([at(path[1], path[2]), at(path[4], path[5])])
            }
            _ => None,
        }
    }

    fn spun(&self, id: TreeID, by: f64, about: [f64; 2], out: &mut Vec<Turned>) -> Res<()> {
        if self.kind(id) == Some(NodeKind::Group) {
            for c in self.children(id) {
                self.spun(c, by, about, out)?;
            }
            return Ok(());
        }
        let local = match self.tree.parent(id) {
            Some(TreeParentId::Node(p)) => geom::apply(geom::invert(self.turn(p)), about),
            _ => about,
        };
        let spin = geom::rotation(by, [local[0], local[1], 0.0, 0.0]);
        if let Some([a, b]) = self.line_ends(id) {
            let [a, b] = [geom::apply(spin, a), geom::apply(spin, b)];
            for v in a.into_iter().chain(b) {
                within(Some(v), -MAX_LENGTH, MAX_LENGTH, "x")?;
            }
            let path = [
                MOVE,
                a[0] as f32,
                a[1] as f32,
                LINE,
                b[0] as f32,
                b[1] as f32,
            ];
            out.push(Turned::Line(id, path.to_vec()));
            return Ok(());
        }
        let [x, y, w, h] = self.bounds(id);
        let [cx, cy] = geom::apply(spin, [x + w / 2.0, y + h / 2.0]);
        let to = [cx - w / 2.0, cy - h / 2.0, w, h];
        check_frame(to)?;
        let r = (num(&self.meta(id), "rotation") + by).rem_euclid(360.0);
        out.push(Turned::Frame(id, r, to));
        Ok(())
    }

    fn write_turned(&self, turned: Vec<Turned>) -> Res<Vec<String>> {
        for t in turned {
            match t {
                Turned::Line(id, path) => {
                    self.set_path(&id.to_string(), &path)?;
                }
                Turned::Frame(id, r, [x, y, w, h]) => {
                    self.meta(id).insert("rotation", r).map_err(err)?;
                    self.reframe(&id.to_string(), x, y, w, h, false)?;
                }
            }
        }
        Ok(vec![])
    }

    pub(super) fn turn_by(&self, ids: &[String], by: f64, about: [f64; 2]) -> Res<Vec<String>> {
        within(Some(by), -360.0, 360.0, "rotation")?;
        for v in about {
            within(Some(v), -MAX_LENGTH, MAX_LENGTH, "x")?;
        }
        let places = self.places();
        let place = |n: TreeID| places.iter().find(|q| q.id == self.root(n));
        let nodes = ids
            .iter()
            .map(|id| self.layer(id))
            .collect::<Res<Vec<_>>>()?;
        let first = nodes.first().and_then(|&n| place(n));
        let mut out = Vec::new();
        for &n in &nodes {
            let dx = match (first, place(n)) {
                (Some(a), Some(b)) if a.spread == b.spread => a.x - b.x,
                _ => 0.0,
            };
            self.spun(n, by, [about[0] + dx, about[1]], &mut out)?;
        }
        self.write_turned(out)
    }

    fn turn_of_layer(&self, id: TreeID) -> Option<f64> {
        if self.kind(id) != Some(NodeKind::Group) {
            return Some(num(&self.meta(id), "rotation"));
        }
        let all: Vec<Option<f64>> = self
            .children(id)
            .into_iter()
            .map(|c| self.turn_of_layer(c))
            .collect();
        match all.first() {
            Some(&first) if all.iter().all(|&r| r == first) => first,
            _ => None,
        }
    }

    pub(super) fn rotate(&self, ids: &[String], to: f64) -> Res<Vec<String>> {
        within(Some(to), -360.0, 360.0, "rotation")?;
        let to = to.rem_euclid(360.0);
        let mut out = Vec::new();
        for id in ids {
            let n = self.layer(id)?;
            if self.kind(n) != Some(NodeKind::Group) {
                let [x, y, w, h] = self.bounds(n);
                check_frame([x, y, w, h])?;
                out.push(Turned::Frame(n, to, [x, y, w, h]));
                continue;
            }
            let [x, y, w, h] = self.bounds(n);
            let c = geom::apply(self.turn(n), [x + w / 2.0, y + h / 2.0]);
            self.spun(n, to - self.turn_of_layer(n).unwrap_or(0.0), c, &mut out)?;
        }
        self.write_turned(out)
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{children, create, empty, frame, page};
    use super::super::{Command, NewKind, Node};
    use std::rc::Rc;

    fn find(nodes: &[Rc<Node>], id: &str) -> Option<Rc<Node>> {
        nodes.iter().find_map(|n| {
            if n.id == id {
                Some(n.clone())
            } else {
                find(children(n), id)
            }
        })
    }

    fn node(d: &super::Doc, id: &str) -> Rc<Node> {
        find(&page(d).children, id).unwrap()
    }

    fn near(a: [f64; 4], b: [f64; 4]) -> bool {
        a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-3)
    }

    fn turn(d: &mut super::Doc, id: &str, by: f64, about: [f64; 2]) {
        d.apply(Command::Turn {
            ids: vec![id.into()],
            by,
            about,
        })
        .unwrap();
    }

    #[test]
    fn turning_spins_a_layer_about_the_point_and_adds_the_angle() {
        let (mut d, p) = empty();
        let a = create(&mut d, &p, NewKind::Rect, [100.0, 0.0, 20.0, 10.0]);
        turn(&mut d, &a, 90.0, [0.0, 0.0]);
        let f = frame(&node(&d, &a));
        assert!(near(f, [-5.0, -115.0, 20.0, 10.0]), "{f:?}");
        assert_eq!(node(&d, &a).rotation, 90.0);
        turn(&mut d, &a, 300.0, [0.0, 0.0]);
        assert!((node(&d, &a).rotation - 30.0).abs() < 1e-9);
        assert!(
            d.apply(Command::Turn {
                ids: vec![a],
                by: f64::NAN,
                about: [0.0, 0.0]
            })
            .is_err()
        );
    }

    #[test]
    fn a_line_turns_its_ends_and_keeps_no_angle() {
        let (mut d, p) = empty();
        let l = create(&mut d, &p, NewKind::Line, [0.0, 0.0, 100.0, 0.0]);
        turn(&mut d, &l, -90.0, [0.0, 0.0]);
        let f = frame(&node(&d, &l));
        assert!(near(f, [0.0, 0.0, 0.0, 100.0]), "{f:?}");
        assert_eq!(node(&d, &l).rotation, 0.0);
    }

    #[test]
    fn rotating_a_group_turns_its_layers_about_its_centre_as_one_step() {
        let (mut d, p) = empty();
        let a = create(&mut d, &p, NewKind::Rect, [0.0, 0.0, 10.0, 10.0]);
        let b = create(&mut d, &p, NewKind::Rect, [90.0, 0.0, 10.0, 10.0]);
        let g = d
            .apply(Command::Group {
                ids: vec![a.clone(), b],
                frame: false,
            })
            .unwrap()
            .remove(0);
        d.apply(Command::Rotate {
            ids: vec![g.clone()],
            to: 180.0,
        })
        .unwrap();
        let f = frame(&node(&d, &a));
        assert!(near(f, [90.0, 0.0, 10.0, 10.0]), "{f:?}");
        assert_eq!(node(&d, &a).rotation, 180.0);
        assert!(
            d.apply(Command::Rotate {
                ids: vec![g],
                to: 400.0
            })
            .is_err()
        );
        d.apply(Command::Undo).unwrap();
        assert!(near(frame(&node(&d, &a)), [0.0, 0.0, 10.0, 10.0]));
    }
}
